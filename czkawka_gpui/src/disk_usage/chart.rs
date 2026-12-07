//! The state of the disk usage chart: the scanned tree, the directory it shows, its layout,
//! and what the pointer or a click does with it. It holds no UI types, so its rules are tested
//! without a window.

use czkawka_core::common::tool_data::CommonData as _;
use czkawka_core::common::traits::Search as _;
use czkawka_core::tools::disk_usage::layout::{Layout, LayoutItem, LayoutKind, LayoutOptions};
use czkawka_core::tools::disk_usage::tree::{DiskNode, DiskTree, NodeKind};
use czkawka_core::tools::disk_usage::{ContentDetection, DiskUsage, DiskUsageParameters};
use humansize::{BINARY, format_size};

use crate::scan::ScanData;
use crate::settings::disk_usage::DiskUsageSettings;

/// The pixel size of the chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    /// The geometry of the chart of this size, for the layout sampler.
    #[must_use]
    pub fn geometry(self, kind: LayoutKind) -> super::ChartGeometry {
        super::ChartGeometry {
            width: self.width,
            height: self.height,
            kind,
        }
    }
}

/// What a click on the chart did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    /// The pointer was on nothing, or on a file.
    Nothing,
    /// The chart now shows what is inside the directory under the pointer.
    Descended,
}

/// The disk usage chart of one directory.
#[derive(Debug, Clone)]
pub struct Chart {
    tree: DiskTree,
    /// The directory whose content is shown; empty for the scanned folders themselves.
    directory: Vec<u32>,
    kind: LayoutKind,
    settings: DiskUsageSettings,
    layout: Layout,
    /// The pixel size the layout is computed for.
    size: Size,
}

impl Chart {
    /// A chart of a scanned tree.
    #[must_use]
    pub fn new(tree: DiskTree, kind: LayoutKind, settings: DiskUsageSettings) -> Self {
        let mut chart = Self {
            tree,
            directory: Vec::new(),
            kind,
            settings,
            layout: Layout::build_from_roots(&[], &LayoutOptions::new(kind)),
            size: Size { width: 640, height: 480 },
        };
        chart.rebuild();
        chart
    }

    /// Scans the folders of the settings.
    pub fn scan(sd: &ScanData) -> Result<Self, String> {
        let settings = &sd.custom_settings;
        let disk = &settings.disk_usage;
        let content_detection = match disk.content_detection_index {
            0 => ContentDetection::ExtensionOnly,
            2 => ContentDetection::AllFiles,
            _ => ContentDetection::LargeFiles,
        };
        let mut tool = DiskUsage::new(DiskUsageParameters {
            content_detection,
            ignore_excluded_items: disk.ignore_excluded_items,
            ignore_excluded_directories: disk.ignore_excluded_directories,
            ..DiskUsageParameters::new(content_detection)
        });
        crate::scan::set_common_settings(&mut tool, settings, &sd.stop_flag);
        tool.search(&sd.stop_flag, Some(&sd.progress_sender));
        let text = tool.get_text_messages();
        if let Some(critical) = text.critical.clone() {
            return Err(critical);
        }
        // A headless screenshot run asks for the sunburst with CZKAWKA_GPUI_SUNBURST=1.
        let sunburst = disk.sunburst || crate::screenshot_var("CZKAWKA_GPUI_SUNBURST").is_some();
        let kind = if sunburst { LayoutKind::Sunburst } else { LayoutKind::Treemap };
        sd.shared_models.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).shared_disk_usage_state = Some(tool);
        let tree = sd
            .shared_models
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .shared_disk_usage_state
            .as_ref()
            .map_or_else(DiskTree::default, |tool| tool.get_tree().clone());
        Ok(Self::new(tree, kind, disk.clone()))
    }

    /// The layout kind shown.
    #[must_use]
    pub fn kind(&self) -> LayoutKind {
        self.kind
    }

    /// Shows the other layout.
    pub fn toggle_kind(&mut self) {
        self.kind = match self.kind {
            LayoutKind::Treemap => LayoutKind::Sunburst,
            LayoutKind::Sunburst => LayoutKind::Treemap,
        };
        self.rebuild();
    }

    /// Lays the content out again for a chart of `size` pixels. Items too small for it are left out.
    pub fn resize(&mut self, size: Size) {
        if size != self.size {
            self.size = size;
            self.rebuild();
        }
    }

    /// The address of the shown directory, empty for the scanned folders.
    #[must_use]
    pub fn directory(&self) -> &[u32] {
        &self.directory
    }

    /// Whether the chart shows a directory inside the scanned folders.
    #[must_use]
    pub fn is_inside(&self) -> bool {
        !self.directory.is_empty()
    }

    /// The shown part of the tree.
    #[must_use]
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// The geometry of the chart in the given size.
    #[must_use]
    pub fn geometry(&self, size: Size) -> super::ChartGeometry {
        size.geometry(self.kind)
    }

    fn options(&self) -> LayoutOptions {
        let disk = &self.settings;
        let mut options = LayoutOptions::new(self.kind);
        options.max_depth = disk.depth as usize;
        options.min_item_size_px = disk.min_item_px as f32;
        options.canvas_size_px = (self.size.width as f32, self.size.height as f32);
        options.nested_padding = if disk.nested_borders { 0.002 } else { 0.0 };
        options.folder_header_px = if disk.folder_headers { 16.0 } else { 0.0 };
        for (index, enabled) in options.enabled_categories.iter_mut().enumerate() {
            *enabled = !disk.disabled_categories.contains(&index);
        }
        options
    }

    /// Lays out the content of the shown directory again.
    fn rebuild(&mut self) {
        let roots: Vec<DiskNode> = match self.tree.node(&self.directory) {
            Some(directory) => directory.children.clone(),
            None if self.directory.is_empty() => self.tree.roots.clone(),
            None => {
                // The directory is gone, for example after it was deleted; show what is left.
                self.directory = Vec::new();
                self.tree.roots.clone()
            }
        };
        self.layout = Layout::build_from_roots(&roots, &self.options());
    }

    /// The item under a point given in pixels of a chart of `size`.
    #[must_use]
    pub fn item_at(&self, size: Size, x: u32, y: u32) -> Option<&LayoutItem> {
        let (unit_x, unit_y) = self
            .geometry(size)
            .to_unit((x as f32) / (size.width.max(1) as f32), (y as f32) / (size.height.max(1) as f32))?;
        let index = self.layout.hit_test(unit_x, unit_y)?;
        self.layout.items.get(index)
    }

    /// The name and size of an item, for the line under the pointer.
    #[must_use]
    pub fn describe(&self, index: usize) -> Option<(String, String)> {
        let address = self.layout.address(index)?;
        let node = self.tree.node(&address)?;
        let path = self.tree.path(&address)?;
        Some((path.to_string_lossy().to_string(), format_size(node.size, BINARY)))
    }

    /// The index of an item, when it is one.
    #[must_use]
    pub fn index_of(&self, item: &LayoutItem) -> Option<usize> {
        self.layout.items.iter().position(|other| std::ptr::eq(other, item))
    }

    /// What a click on the point does: a directory is entered, anything else is ignored.
    pub fn click(&mut self, size: Size, x: u32, y: u32) -> Click {
        let Some(item) = self.item_at(size, x, y) else {
            return Click::Nothing;
        };
        if item.kind != NodeKind::Directory {
            return Click::Nothing;
        }
        let index = self.index_of(item).unwrap_or(0);
        let Some(address) = self.layout.address(index) else {
            return Click::Nothing;
        };
        // Inside the shown directory the addresses are relative to it.
        self.directory.extend(address);
        self.rebuild();
        Click::Descended
    }

    /// Goes back to the directory that contains the shown one; `false` at the scanned folders.
    pub fn back(&mut self) -> bool {
        if self.directory.pop().is_none() {
            return false;
        }
        self.rebuild();
        true
    }

    /// The path of the shown directory, or an empty string for the scanned folders.
    #[must_use]
    pub fn location(&self) -> String {
        if self.directory.is_empty() {
            return String::new();
        }
        self.tree.path(&self.directory).map_or_else(String::new, |path| path.to_string_lossy().to_string())
    }

    /// The total size of what is shown.
    #[must_use]
    pub fn total_size(&self) -> u64 {
        self.layout.items.iter().filter(|item| item.parent.is_none()).map(|item| item.size).sum()
    }
}

#[cfg(test)]
mod tests {
    /// A tree for tests: two folders with files, like a small home directory.
    use czkawka_core::tools::disk_usage::category::FileCategory;
    use czkawka_core::tools::disk_usage::layout::Shape;

    use super::*;
    pub(super) fn sample_tree() -> DiskTree {
        let videos = DiskNode::directory(
            "Videos",
            vec![DiskNode::file("a.mp4", 900, FileCategory::Video), DiskNode::file("b.mp4", 600, FileCategory::Video)],
        );
        let music = DiskNode::directory("Music", vec![DiskNode::file("song.mp3", 300, FileCategory::Audio)]);
        DiskTree::new(vec![videos, music, DiskNode::file("notes.txt", 40, FileCategory::Document)])
    }

    const SIZE: Size = Size { width: 400, height: 400 };

    fn chart(kind: LayoutKind) -> Chart {
        let mut chart = Chart::new(sample_tree(), kind, DiskUsageSettings::default());
        chart.resize(SIZE);
        chart
    }

    #[test]
    fn hover_names_the_item_under_the_pointer() {
        let chart = chart(LayoutKind::Treemap);

        // The biggest folder comes first, so it fills the top half of the treemap.
        let top = chart.item_at(SIZE, 10, 10).expect("the top left corner is inside an item");
        let bottom = chart.item_at(SIZE, 10, 390).expect("the bottom left corner is inside an item");

        let (top_name, top_size) = chart.describe(chart.index_of(top).unwrap()).unwrap();
        let (bottom_name, bottom_size) = chart.describe(chart.index_of(bottom).unwrap()).unwrap();
        assert!(top_name.contains("a.mp4") || top_name.contains("Videos"), "{top_name}");
        assert!(top_size == "1.46 KiB", "{top_name} is {top_size}");
        assert!(!bottom_name.is_empty() && !bottom_size.is_empty(), "{bottom_name} has a name and a size");
        assert_ne!(top_name, bottom_name, "two different items are named");
    }

    #[test]
    fn hover_outside_the_circle_of_the_sunburst_names_nothing() {
        let chart = chart(LayoutKind::Sunburst);

        assert!(chart.item_at(SIZE, 2, 2).is_none(), "the corner is outside the circle");
        assert!(chart.item_at(Size { width: 100, height: 50 }, 99, 49).is_none(), "outside the centred square");
        // The middle of the first arc of the layout is inside that item.
        let Some(Shape::Arc {
            start_angle,
            end_angle,
            inner_radius,
            outer_radius,
        }) = chart.layout().items.first().map(|item| item.shape)
        else {
            panic!("the sunburst lays out arcs");
        };
        let (angle, radius) = (f32::midpoint(start_angle, end_angle), f32::midpoint(inner_radius, outer_radius));
        let (dx, dy) = (radius * angle.sin() / 2.0, -radius * angle.cos() / 2.0);
        let x = ((0.5 + dx) * SIZE.width as f32) as u32;
        let y = ((0.5 + dy) * SIZE.height as f32) as u32;
        let hovered = chart.item_at(SIZE, x, y).expect("the middle of an arc is inside it");
        let (name, _) = chart.describe(chart.index_of(hovered).unwrap()).unwrap();
        assert!(!name.is_empty(), "the item is named: {name}");
    }

    #[test]
    fn a_point_outside_the_chart_names_nothing() {
        let chart = chart(LayoutKind::Treemap);

        assert!(chart.item_at(SIZE, 400, 10).is_none());
        assert!(chart.item_at(Size { width: 0, height: 0 }, 0, 0).is_none());
    }

    #[test]
    fn clicking_a_directory_descends_and_back_returns() {
        let mut chart = chart(LayoutKind::Treemap);
        let videos = chart.item_at(SIZE, 10, 10).expect("the pointer is on an item");
        let index = chart.index_of(videos).unwrap();
        assert_eq!(chart.layout().items[index].kind, NodeKind::Directory);

        assert_eq!(chart.click(SIZE, 10, 10), Click::Descended);

        assert!(chart.is_inside());
        assert!(chart.location().ends_with("Videos"), "{}", chart.location());
        assert!(chart.layout().items.iter().any(|item| item.size == 900), "the files of the folder are laid out");

        assert!(chart.back());

        assert!(!chart.is_inside());
        assert!(!chart.back(), "the scanned folders have no parent");
        assert_eq!(chart.click(SIZE, 10, 10), Click::Descended, "the tree is still there");
    }

    #[test]
    fn clicking_a_file_or_nothing_changes_nothing() {
        let mut chart = chart(LayoutKind::Treemap);

        let before = chart.layout().items.len();
        assert_eq!(chart.click(SIZE, 500, 500), Click::Nothing);
        let notes = chart.layout().items.iter().position(|item| item.size == 40).expect("the file is laid out");
        let shape = chart.layout().items[notes].shape;
        let Shape::Rect { x, y, .. } = shape else { panic!("a treemap item is a rectangle") };
        let point_x = ((x + 0.01) * (SIZE.width as f32)) as u32;
        let point_y = (y * (SIZE.height as f32)) as u32 + 2;

        assert_eq!(chart.click(SIZE, point_x.max(1), point_y), Click::Nothing, "a file is not entered");
        assert_eq!(chart.layout().items.len(), before);
    }

    #[test]
    fn the_other_layout_shows_the_same_tree() {
        let mut chart = chart(LayoutKind::Treemap);
        let total = chart.total_size();

        chart.toggle_kind();

        assert_eq!(chart.kind(), LayoutKind::Sunburst);
        assert_eq!(chart.total_size(), total);
        assert!(!chart.layout().items.is_empty());
    }

    #[test]
    fn a_smaller_chart_leaves_out_what_does_not_fit() {
        let mut chart = chart(LayoutKind::Treemap);
        let before = chart.layout().items.len();

        chart.resize(Size { width: 4000, height: 4000 });

        assert!(
            chart.layout().items.len() >= before,
            "a bigger chart shows at least as many items: {} before, {} after",
            before,
            chart.layout().items.len()
        );
    }
}
