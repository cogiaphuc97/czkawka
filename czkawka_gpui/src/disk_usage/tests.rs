//! Tests of the disk usage rasteriser, ported from krokiet.

use czkawka_core::tools::disk_usage::category::FileCategory;
use czkawka_core::tools::disk_usage::layout::{Layout, LayoutKind, LayoutOptions, Shape};
use czkawka_core::tools::disk_usage::tree::{DiskNode, DiskTree};

use super::paint::item_color;
use super::rectangles::{draw_framed, header_color};
use super::sunburst::{SunburstSampler, antialiased_pixel, exact_antialiased_pixel};
use super::{ChartGeometry, RenderSettings, render_chart};

pub(super) fn sample_layout(kind: LayoutKind) -> Layout {
    let root = DiskNode::directory(
        "/root",
        vec![
            DiskNode::file("song.mp3", 300, FileCategory::Audio),
            DiskNode::file("program.bin", 100, FileCategory::Binary),
        ],
    );
    let options = LayoutOptions {
        min_size_fraction: 0.0,
        ..LayoutOptions::new(kind)
    };
    Layout::build(&DiskTree::new(vec![root]), &options)
}

pub(super) fn settings(width: u32, height: u32, kind: LayoutKind, levels: usize) -> RenderSettings {
    RenderSettings {
        geometry: ChartGeometry { width, height, kind },
        levels,
        dark_theme: true,
        nested_borders: false,
        highlight: None,
    }
}

pub(super) fn pixel(bytes: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let offset = ((y * width + x) * 4) as usize;
    [bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]]
}

#[test]
fn group_outline_without_headers_gets_lighter_on_deeper_levels() {
    let inner = DiskNode::directory("inner", vec![DiskNode::file("song.mp3", 300, FileCategory::Audio)]);
    let root = DiskNode::directory("/root", vec![inner]);
    let options = LayoutOptions {
        canvas_size_px: (200.0, 200.0),
        min_item_size_px: 0.0,
        nested_padding: 0.0,
        ..LayoutOptions::new(LayoutKind::Treemap)
    };
    let layout = Layout::build(&DiskTree::new(vec![root]), &options);
    let buffer = render_chart(&layout, &settings(200, 200, LayoutKind::Treemap, usize::MAX), &|| true).unwrap();

    assert_eq!(pixel(buffer.as_raw(), 200, 100, 0), header_color(1), "the inner directory covers the whole chart and wins");
    assert_eq!(pixel(buffer.as_raw(), 200, 199, 100), header_color(1));
    assert!(header_color(1)[0] > header_color(0)[0]);
}

#[test]
fn folder_header_is_grey_and_lighter_on_deeper_levels() {
    let root = DiskNode::directory("/root", vec![DiskNode::file("song.mp3", 300, FileCategory::Audio)]);
    let options = LayoutOptions {
        canvas_size_px: (200.0, 200.0),
        folder_header_px: 20.0,
        min_item_size_px: 0.0,
        nested_padding: 0.0,
        ..LayoutOptions::new(LayoutKind::Treemap)
    };
    let layout = Layout::build(&DiskTree::new(vec![root]), &options);
    let buffer = render_chart(&layout, &settings(200, 200, LayoutKind::Treemap, usize::MAX), &|| true).unwrap();

    let file = layout.items.iter().find(|item| item.depth == 1).unwrap();
    assert_eq!(pixel(buffer.as_raw(), 200, 100, 5), header_color(0));
    assert_eq!(pixel(buffer.as_raw(), 200, 199, 100), header_color(0), "right side of the group");
    assert_eq!(pixel(buffer.as_raw(), 200, 100, 199), header_color(0), "bottom of the group");
    assert_eq!(pixel(buffer.as_raw(), 200, 0, 100), header_color(0), "left side of the group");
    assert!(header_color(1)[0] > header_color(0)[0]);
    assert_eq!(header_color(100), [140, 140, 140, 255]);
    assert_eq!(pixel(buffer.as_raw(), 200, 100, 100), item_color(file));
}

#[test]
fn image_has_requested_size() {
    let layout = sample_layout(LayoutKind::Treemap);
    let buffer = render_chart(&layout, &settings(120, 80, LayoutKind::Treemap, usize::MAX), &|| true).unwrap();

    assert_eq!((buffer.width(), buffer.height()), (120, 80));
}

#[test]
fn middle_of_a_file_has_the_colour_of_its_category() {
    let layout = sample_layout(LayoutKind::Treemap);
    let buffer = render_chart(&layout, &settings(100, 100, LayoutKind::Treemap, usize::MAX), &|| true).unwrap();

    let audio = layout.items.iter().find(|item| item.category == FileCategory::Audio && item.depth == 1).unwrap();
    let Shape::Rect { x, y, width, height } = audio.shape else {
        panic!("treemap uses rectangles")
    };
    let [red, green, blue] = FileCategory::Audio.color();
    let middle = pixel(buffer.as_raw(), 100, ((x + width / 2.0) * 100.0) as u32, ((y + height / 2.0) * 100.0) as u32);
    assert_eq!(middle, [red, green, blue, 255]);
}

#[test]
fn files_outside_the_highlight_are_faded() {
    let layout = sample_layout(LayoutKind::Treemap);
    let mut faded_settings = settings(100, 100, LayoutKind::Treemap, usize::MAX);
    faded_settings.highlight = Some(vec![false; layout.items.len()]);
    let buffer = render_chart(&layout, &faded_settings, &|| true).unwrap();

    let audio = layout.items.iter().find(|item| item.category == FileCategory::Audio && item.depth == 1).unwrap();
    let Shape::Rect { x, y, width, height } = audio.shape else {
        panic!("treemap uses rectangles")
    };
    let [red, green, blue] = FileCategory::Audio.color();
    let middle = pixel(buffer.as_raw(), 100, ((x + width / 2.0) * 100.0) as u32, ((y + height / 2.0) * 100.0) as u32);
    assert_ne!(middle, [red, green, blue, 255]);
}

#[test]
fn rectangles_are_separated_by_a_one_pixel_line_of_one_colour() {
    let layout = sample_layout(LayoutKind::Treemap);
    let audio = layout.items.iter().find(|item| item.category == FileCategory::Audio && item.depth == 1).unwrap();
    let Shape::Rect { x, y, width, height } = audio.shape else {
        panic!("treemap uses rectangles")
    };
    let (right, middle) = (((x + width) * 100.0).round() as u32, ((y + height / 2.0) * 100.0) as u32);
    let [red, green, blue] = FileCategory::Audio.color();

    let buffer = render_chart(&layout, &settings(100, 100, LayoutKind::Treemap, usize::MAX), &|| true).unwrap();

    assert_eq!(
        pixel(buffer.as_raw(), 100, right - 1, middle),
        super::LINE_DARK,
        "the last column of the rectangle is the line"
    );
    assert_eq!(pixel(buffer.as_raw(), 100, right - 2, middle), [red, green, blue, 255], "the line is a single pixel");
    assert_ne!(pixel(buffer.as_raw(), 100, right, middle), super::LINE_DARK, "the next rectangle starts right after it");
}

#[test]
fn nested_borders_make_the_frame_around_a_directory_darker() {
    let root = DiskNode::directory(
        "/root",
        vec![
            DiskNode::file("song.mp3", 300, FileCategory::Audio),
            DiskNode::file("program.bin", 100, FileCategory::Binary),
        ],
    );
    let options = LayoutOptions {
        min_size_fraction: 0.0,
        nested_padding: 0.05,
        ..LayoutOptions::new(LayoutKind::Treemap)
    };
    let layout = Layout::build(&DiskTree::new(vec![root]), &options);
    let edge = |nested_borders: bool| {
        let mut settings = settings(100, 100, LayoutKind::Treemap, usize::MAX);
        settings.nested_borders = nested_borders;
        let buffer = render_chart(&layout, &settings, &|| true).unwrap();
        pixel(buffer.as_raw(), 100, 99, 50)
    };

    assert_eq!(edge(false), header_color(0));
    assert!(edge(true)[0] < edge(false)[0], "the frame of the directory is darker than without nested borders");
}

#[test]
fn rectangle_one_pixel_wide_is_only_the_line() {
    let files = (0..6)
        .map(|index| DiskNode::file(format!("f{index}"), if index == 0 { 10_000 } else { 1 }, FileCategory::Audio))
        .collect();
    let tree = DiskTree::new(vec![DiskNode::directory("/root", files)]);
    let options = LayoutOptions {
        min_size_fraction: 0.0,
        nested_padding: 0.0,
        ..LayoutOptions::new(LayoutKind::Treemap)
    };
    let layout = Layout::build(&tree, &options);

    let buffer = render_chart(&layout, &settings(60, 60, LayoutKind::Treemap, usize::MAX), &|| true).unwrap();

    let column_colors = (1..59).map(|y| pixel(buffer.as_raw(), 60, 59, y)).collect::<Vec<_>>();
    assert!(
        column_colors.iter().all(|color| *color == header_color(0)),
        "sub-pixel rectangles leave only the frame of the directory in the last column"
    );
}

#[test]
fn stale_request_is_dropped() {
    let layout = sample_layout(LayoutKind::Treemap);

    assert!(render_chart(&layout, &settings(100, 100, LayoutKind::Treemap, 4), &|| false).is_none());
}

#[test]
fn sunburst_is_a_centred_circle_with_background_in_the_corners() {
    let layout = sample_layout(LayoutKind::Sunburst);
    let buffer = render_chart(&layout, &settings(200, 100, LayoutKind::Sunburst, 4), &|| true).unwrap();

    let corner = pixel(buffer.as_raw(), 200, 2, 2);
    assert_eq!(corner[3], 0, "nothing is drawn outside the circle, so the window shows through");
    let ring_pixel = pixel(buffer.as_raw(), 200, 110, 50 - 26);
    assert_eq!(ring_pixel[3], 255, "a pixel in the middle of the first ring is fully covered");
}

#[test]
fn positions_outside_the_sunburst_square_are_not_on_the_chart() {
    let geometry = ChartGeometry {
        width: 200,
        height: 100,
        kind: LayoutKind::Sunburst,
    };

    assert_eq!(geometry.to_unit(0.5, 0.5), Some((0.5, 0.5)));
    assert_eq!(geometry.to_unit(0.05, 0.5), None);
    let flat = ChartGeometry {
        kind: LayoutKind::Treemap,
        ..geometry
    };
    assert_eq!(flat.to_unit(0.05, 0.5), Some((0.05, 0.5)));
}

/// Directories of every size with files of different sizes, so there are arcs of all widths on every ring.
pub(super) fn varied_sunburst_layout() -> Layout {
    let mut seed = 12_345_u64;
    let mut next = move |limit: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % limit + 1
    };
    let categories = [FileCategory::Audio, FileCategory::Binary, FileCategory::Document];
    let directories = (0..14)
        .map(|directory| {
            let files = (0..9)
                .map(|file| DiskNode::file(format!("f{file}"), next(1000), categories[(file + directory) % categories.len()]))
                .collect::<Vec<_>>();
            let inner = DiskNode::directory(
                format!("inner{directory}"),
                (0..5).map(|file| DiskNode::file(format!("i{file}"), next(300), FileCategory::Video)).collect(),
            );
            DiskNode::directory(format!("d{directory}"), files.into_iter().chain([inner]).collect())
        })
        .collect();
    let options = LayoutOptions {
        max_depth: 4,
        min_arc_angle: 0.03,
        min_size_fraction: 0.0,
        ..LayoutOptions::new(LayoutKind::Sunburst)
    };
    Layout::build(&DiskTree::new(vec![DiskNode::directory("/root", directories)]), &options)
}

#[test]
fn skipping_the_corner_check_far_from_edges_gives_the_same_picture() {
    let layout = varied_sunburst_layout();
    let radius_px = 150.0;
    let sampler = SunburstSampler::new(&layout, 4, radius_px);
    let colors = |index: usize| layout.items.get(index).map(item_color);

    for row in 0..300_u32 {
        for column in 0..300_u32 {
            let offset = (column as f32 + 0.5 - radius_px, row as f32 + 0.5 - radius_px);
            assert_eq!(
                antialiased_pixel(&sampler, offset, &colors),
                exact_antialiased_pixel(&sampler, offset, &colors),
                "pixel {column},{row} differs"
            );
        }
    }
}

/// The way rectangles were drawn before: the whole rectangle in the line colour, then the fill over it.
pub(super) fn old_fill_rect(bytes: &mut [u8], image_width: u32, rect: (u32, u32, u32, u32), color: [u8; 4]) {
    let (left, top, right, bottom) = rect;
    if right <= left || bottom <= top {
        return;
    }
    let (left, columns) = (left as usize, (right.min(image_width) as usize).saturating_sub(left as usize));
    bytes
        .chunks_exact_mut(image_width as usize * 4)
        .skip(top as usize)
        .take((bottom - top) as usize)
        .flat_map(|row| row.as_chunks_mut::<4>().0.iter_mut().skip(left).take(columns))
        .for_each(|pixel| pixel.copy_from_slice(&color));
}

pub(super) fn old_draw_framed(bytes: &mut [u8], image_width: u32, rect: (u32, u32, u32, u32), color: [u8; 4], line: [u8; 4]) {
    let (left, top, right, bottom) = rect;
    old_fill_rect(bytes, image_width, (left, top, right, bottom), line);
    old_fill_rect(bytes, image_width, (left, top, right.saturating_sub(1), bottom.saturating_sub(1)), color);
}

#[test]
fn framed_rectangle_looks_as_before_for_every_size_including_clipped_and_thin_ones() {
    let (width, height) = (40_u32, 30_u32);
    for left in [0, 3, 38] {
        for top in [0, 2, 29] {
            for right in [0, 1, 2, 4, 39, 40, 45] {
                for bottom in [0, 1, 3, 30, 33] {
                    let (mut old, mut new) = (vec![9_u8; (width * height * 4) as usize], vec![9_u8; (width * height * 4) as usize]);
                    old_draw_framed(&mut old, width, (left, top, right, bottom), [10, 20, 30, 255], [1, 2, 3, 255]);
                    draw_framed(&mut new, width, (left, top, right, bottom), [10, 20, 30, 255], [1, 2, 3, 255]);
                    assert_eq!(old, new, "rect {left},{top},{right},{bottom}");
                }
            }
        }
    }
}

#[test]
#[ignore = "timing only, run with --ignored --nocapture"]
#[expect(clippy::print_stdout, reason = "timing output is the purpose of this test")]
pub(super) fn timing_of_filling_rectangles() {
    let (width, height) = (1200_u32, 800_u32);
    let mut bytes = vec![0_u8; (width * height * 4) as usize];
    let rects = (0..400_u32)
        .map(|i| ((i * 7) % 600, (i * 3) % 400, 600 + (i * 5) % 600, 400 + (i * 11) % 400))
        .collect::<Vec<_>>();
    let mut time = |draw: &dyn Fn(&mut [u8], (u32, u32, u32, u32))| {
        let start = std::time::Instant::now();
        for _ in 0..5 {
            for rect in &rects {
                draw(&mut bytes, *rect);
            }
        }
        start.elapsed()
    };
    let old = time(&|bytes, rect| old_draw_framed(bytes, width, rect, [10, 20, 30, 255], [1, 2, 3, 255]));
    let new = time(&|bytes, rect| draw_framed(bytes, width, rect, [10, 20, 30, 255], [1, 2, 3, 255]));
    println!("draw_framed over 2000 big rectangles: old {old:?}, new {new:?}");
}

#[test]
#[ignore = "timing only, run with --ignored --nocapture"]
#[expect(clippy::print_stdout, reason = "timing output is the purpose of this test")]
pub(super) fn timing_of_sunburst_pixels() {
    let layout = varied_sunburst_layout();
    let radius_px = 500.0;
    let sampler = SunburstSampler::new(&layout, 4, radius_px);
    let colors = |index: usize| layout.items.get(index).map(item_color);
    let pixels = || (0..1000_u32).flat_map(|row| (0..1000_u32).map(move |column| (column as f32 + 0.5 - radius_px, row as f32 + 0.5 - radius_px)));
    let start = std::time::Instant::now();
    let exact = pixels().filter(|offset| exact_antialiased_pixel(&sampler, *offset, &colors).is_some()).count();
    let exact_time = start.elapsed();
    let start = std::time::Instant::now();
    let fast = pixels().filter(|offset| antialiased_pixel(&sampler, *offset, &colors).is_some()).count();
    println!(
        "sunburst 1000x1000 pixels: exact {exact_time:?}, with the fast path {:?} ({exact} and {fast} drawn)",
        start.elapsed()
    );
}

#[test]
fn render_chart_returns_an_image_for_both_layouts() {
    for kind in [LayoutKind::Treemap, LayoutKind::Sunburst] {
        let layout = sample_layout(kind);
        let image = render_chart(&layout, &settings(300, 200, kind, 4), &|| true);
        assert!(image.is_some(), "no image for {kind:?}");
    }
}
