//! Rasteriser of the disk usage chart: turns a layout into RGBA pixels for the treemap and the sunburst.

use czkawka_core::tools::disk_usage::layout::{Layout, LayoutKind};

use self::rectangles::draw_rectangles;
use self::sunburst::draw_sunburst;

pub(super) const BACKGROUND_DARK: [u8; 4] = [30, 30, 30, 255];
pub(super) const BACKGROUND_LIGHT: [u8; 4] = [248, 248, 248, 255];
pub(super) const NEUTRAL_ITEM: [u8; 3] = [96, 96, 96];
pub(super) const DIRECTORY_BRIGHTNESS: f32 = 0.62;
/// Colour of the one-pixel lines between rectangles; the same for every rectangle, so they show up on any fill.
pub(super) const LINE_DARK: [u8; 4] = [52, 56, 64, 255];
pub(super) const LINE_LIGHT: [u8; 4] = [255, 255, 255, 255];
/// Directory frames, when nested borders are on, are this much darker than the lines between rectangles.
pub(super) const NESTED_FRAME_BRIGHTNESS: f32 = 0.4;
pub(super) const HEADER_BASE_GREY: u32 = 52;
pub(super) const HEADER_GREY_STEP: u32 = 9;
pub(super) const HEADER_MAX_GREY: u32 = 140;
pub(super) const FADED_AMOUNT: f32 = 0.82;
pub(super) const HATCH_SPACING_PX: usize = 9;
pub(super) const HATCH_THICKNESS_PX: usize = 2;
pub(super) const HATCH_BRIGHTNESS: f32 = 0.7;

/// Pixel size of the chart and where inside it the layout is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartGeometry {
    pub width: u32,
    pub height: u32,
    pub kind: LayoutKind,
}

impl ChartGeometry {
    /// The sunburst is a circle, so it gets the biggest centred square; everything else fills the whole chart.
    pub(super) fn drawing_area(self) -> (u32, u32, u32, u32) {
        if self.kind == LayoutKind::Sunburst {
            let side = self.width.min(self.height);
            ((self.width - side) / 2, (self.height - side) / 2, side, side)
        } else {
            (0, 0, self.width, self.height)
        }
    }

    /// Converts a position given as shares of the chart size into the unit square the layout uses.
    pub fn to_unit(self, x_share: f32, y_share: f32) -> Option<(f32, f32)> {
        let (left, top, width, height) = self.drawing_area();
        if width == 0 || height == 0 {
            return None;
        }
        let x = (x_share * self.width as f32 - left as f32) / width as f32;
        let y = (y_share * self.height as f32 - top as f32) / height as f32;
        ((0.0..1.0).contains(&x) && (0.0..1.0).contains(&y)).then_some((x, y))
    }
}

pub struct RenderSettings {
    pub geometry: ChartGeometry,
    /// Number of rings or rows, needed to place the rings of the sunburst.
    pub levels: usize,
    pub dark_theme: bool,
    /// A directory keeps its own frame around what is inside, so the lines pile up with every level of nesting;
    /// without it, entries fill their directory and only the faint border of each rectangle is left.
    pub nested_borders: bool,
    /// For every layout item whether it has the highlighted extension; files that do not are drawn faded.
    pub highlight: Option<Vec<bool>>,
}

/// Returns `None` when `is_current` reports that the result is no longer wanted.
pub fn render_chart(layout: &Layout, settings: &RenderSettings, is_current: &(dyn Fn() -> bool + Sync)) -> Option<image::RgbaImage> {
    let ChartGeometry { width, height, kind } = settings.geometry;

    // Starts fully transparent, so whatever is not drawn shows the background of the window in any theme
    let buffer = image::RgbaImage::new(width.max(1), height.max(1));
    let (buffer_width, buffer_height) = (buffer.width(), buffer.height());
    let mut bytes = buffer.into_raw();
    let drawn = match kind {
        LayoutKind::Sunburst => draw_sunburst(&mut bytes, layout, settings, is_current),
        LayoutKind::Treemap => draw_rectangles(&mut bytes, layout, settings, is_current),
    };
    drawn.then(|| image::RgbaImage::from_raw(buffer_width, buffer_height, bytes)).flatten()
}

pub mod chart;
pub mod scan;

mod paint;
mod rectangles;
mod sunburst;

#[cfg(test)]
mod tests;
