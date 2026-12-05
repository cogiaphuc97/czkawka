//! Rasteriser for the treemap layout.

use czkawka_core::tools::disk_usage::category::FileCategory;
use czkawka_core::tools::disk_usage::layout::{Layout, LayoutItem, LayoutKind, Shape};
use czkawka_core::tools::disk_usage::tree::{CategorySizes, NodeKind};

use super::paint::{blend, fill_rect, scale_color, tile_color};
use super::{
    BACKGROUND_DARK, BACKGROUND_LIGHT, HATCH_BRIGHTNESS, HATCH_SPACING_PX, HATCH_THICKNESS_PX, HEADER_BASE_GREY, HEADER_GREY_STEP, HEADER_MAX_GREY, LINE_DARK, LINE_LIGHT,
    NESTED_FRAME_BRIGHTNESS, RenderSettings,
};

pub(super) fn draw_rectangles(bytes: &mut [u8], layout: &Layout, settings: &RenderSettings, is_current: &(dyn Fn() -> bool + Sync)) -> bool {
    let (width, height) = (settings.geometry.width, settings.geometry.height);
    for (index, item) in layout.items.iter().enumerate() {
        if index % 512 == 0 && !is_current() {
            return false;
        }
        let Some(rect) = pixel_rect(item, width, height) else {
            continue;
        };
        match (&item.composition, settings.geometry.kind) {
            (Some(composition), LayoutKind::Treemap) => {
                draw_directory_block(bytes, width, rect, composition, usize::from(item.depth), directory_line(settings));
            }
            (None, LayoutKind::Treemap) if item.kind == NodeKind::Directory => {
                let fill = directory_background(settings, usize::from(item.depth));
                draw_framed(bytes, width, rect, fill, directory_line(settings));
                draw_header(bytes, width, rect, item, height);
            }
            _ => draw_framed(bytes, width, rect, tile_color(item, index, settings), tile_line(settings)),
        }
    }
    draw_directory_frames(bytes, layout, settings);
    true
}

pub(super) fn pixel_rect(item: &LayoutItem, image_width: u32, image_height: u32) -> Option<(u32, u32, u32, u32)> {
    let Shape::Rect { x, y, width, height } = item.shape else {
        return None;
    };
    let left = (x * image_width as f32).round() as u32;
    let top = (y * image_height as f32).round() as u32;
    let right = ((x + width) * image_width as f32).round() as u32;
    let bottom = ((y + height) * image_height as f32).round() as u32;
    (right > left && bottom > top).then_some((left, top, right, bottom))
}

/// Draws the sides of every opened directory over what is inside, in the grey of its level, so the whole group is
/// outlined and the outline gets lighter with every level; deeper directories come later and win at shared edges.
/// With a header the top side is the header itself.
pub(super) fn draw_directory_frames(bytes: &mut [u8], layout: &Layout, settings: &RenderSettings) {
    let (width, height) = (settings.geometry.width, settings.geometry.height);
    let opened = layout.items.iter().filter(|item| item.kind == NodeKind::Directory && item.composition.is_none());
    for item in opened {
        let Some((left, top, right, bottom)) = pixel_rect(item, width, height) else {
            continue;
        };
        let color = frame_color(item.depth, settings);
        fill_rect(bytes, width, (left, top, left + 1, bottom), color);
        fill_rect(bytes, width, (right.saturating_sub(1).max(left), top, right, bottom), color);
        fill_rect(bytes, width, (left, bottom.saturating_sub(1).max(top), right, bottom), color);
        if item.header_height <= 0.0 {
            fill_rect(bytes, width, (left, top, right, top + 1), color);
        }
    }
}

/// Outline of an opened directory: the grey of its level, darker with nested borders so it stands out from its content.
pub(super) fn frame_color(depth: u16, settings: &RenderSettings) -> [u8; 4] {
    let color = header_color(depth);
    if settings.nested_borders { scale_color(color, NESTED_FRAME_BRIGHTNESS) } else { color }
}

/// The bar along the top of a directory that holds its name: grey, lighter with every level, so the white text stays readable.
pub(super) fn header_color(depth: u16) -> [u8; 4] {
    let level = (HEADER_BASE_GREY + u32::from(depth) * HEADER_GREY_STEP).min(HEADER_MAX_GREY) as u8;
    [level, level, level, 255]
}

/// The bar along the top of a directory that holds its name.
pub(super) fn draw_header(bytes: &mut [u8], image_width: u32, rect: (u32, u32, u32, u32), item: &LayoutItem, image_height: u32) {
    if item.header_height <= 0.0 {
        return;
    }
    let (left, top, right, bottom) = rect;
    let header_bottom = (top + (item.header_height * image_height as f32).round() as u32).min(bottom.saturating_sub(1));
    fill_rect(bytes, image_width, (left, top, right.saturating_sub(1), header_bottom), header_color(item.depth));
}

/// The line along the right and bottom edge of every rectangle. Neighbours meet in one pixel, whatever their colours,
/// and a rectangle only a pixel wide is that line.
pub(super) fn tile_line(settings: &RenderSettings) -> [u8; 4] {
    if settings.dark_theme { LINE_DARK } else { LINE_LIGHT }
}

/// What a directory draws along its own edge: the same line, or, with nested borders, a darker one that stands out from its content.
pub(super) fn directory_line(settings: &RenderSettings) -> [u8; 4] {
    if settings.nested_borders {
        scale_color(tile_line(settings), NESTED_FRAME_BRIGHTNESS)
    } else {
        tile_line(settings)
    }
}

/// The fill with a `line` along its right and bottom edge; every pixel is written once.
pub(super) fn draw_framed(bytes: &mut [u8], image_width: u32, rect: (u32, u32, u32, u32), color: [u8; 4], line: [u8; 4]) {
    let (left, top, right, bottom) = rect;
    fill_rect(bytes, image_width, (left, top, right.saturating_sub(1), bottom.saturating_sub(1)), color);
    fill_rect(bytes, image_width, (right.saturating_sub(1).max(left), top, right, bottom), line);
    fill_rect(
        bytes,
        image_width,
        (left, bottom.saturating_sub(1).max(top), right.saturating_sub(1).max(left), bottom),
        line,
    );
}

/// Background of a directory that has its entries drawn inside it; deeper directories are a little lighter.
pub(super) fn directory_background(settings: &RenderSettings, depth: usize) -> [u8; 4] {
    let background = if settings.dark_theme { BACKGROUND_DARK } else { BACKGROUND_LIGHT };
    let [red, green, blue] = FileCategory::Folder.color();
    blend(background, [red, green, blue, 255], (0.10 + depth as f32 * 0.03).min(0.5))
}

/// A directory with nothing drawn inside: bands show what kinds of files it holds (the biggest on the left),
/// and diagonal lines tell it apart from a file.
pub(super) fn draw_directory_block(bytes: &mut [u8], image_width: u32, rect: (u32, u32, u32, u32), composition: &CategorySizes, depth: usize, line: [u8; 4]) {
    let (left, top, right, bottom) = rect;
    let mut bands = FileCategory::ALL
        .iter()
        .zip(composition)
        .filter(|(_, size)| **size > 0)
        .map(|(category, size)| (*category, *size))
        .collect::<Vec<_>>();
    bands.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
    let total = bands.iter().map(|(_, size)| *size as f64).sum::<f64>();

    let mut band_start = f64::from(left);
    for (category, size) in &bands {
        let band_end = (band_start + f64::from(right - left) * *size as f64 / total).min(f64::from(right));
        let [red, green, blue] = category.color();
        let shade = (0.78 + depth as f32 * 0.04).min(1.0);
        fill_rect(
            bytes,
            image_width,
            (band_start.round() as u32, top, band_end.round() as u32, bottom),
            scale_color([red, green, blue, 255], shade),
        );
        band_start = band_end;
    }
    draw_hatch(bytes, image_width, rect);

    fill_rect(bytes, image_width, (right.saturating_sub(1), top, right, bottom), line);
    fill_rect(bytes, image_width, (left, bottom.saturating_sub(1), right, bottom), line);
}

pub(super) fn draw_hatch(bytes: &mut [u8], image_width: u32, rect: (u32, u32, u32, u32)) {
    let (left, top, right, bottom) = rect;
    let rows = bytes
        .chunks_exact_mut(image_width as usize * 4)
        .enumerate()
        .skip(top as usize)
        .take((bottom - top) as usize);
    for (row_index, row) in rows {
        let columns = row
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
            .skip(left as usize)
            .take((right.min(image_width) - left) as usize);
        for (column_index, pixel) in columns {
            let diagonal = (column_index - left as usize + row_index - top as usize) % HATCH_SPACING_PX;
            if diagonal < HATCH_THICKNESS_PX {
                pixel.iter_mut().take(3).for_each(|channel| *channel = (f32::from(*channel) * HATCH_BRIGHTNESS) as u8);
            }
        }
    }
}
