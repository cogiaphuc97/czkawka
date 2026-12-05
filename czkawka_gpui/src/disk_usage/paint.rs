//! Color helpers shared by the treemap and the sunburst rasterisers.

use czkawka_core::tools::disk_usage::layout::LayoutItem;
use czkawka_core::tools::disk_usage::tree::NodeKind;

use super::{DIRECTORY_BRIGHTNESS, FADED_AMOUNT, NEUTRAL_ITEM, RenderSettings};

pub(super) fn blend(base: [u8; 4], overlay: [u8; 4], amount: f32) -> [u8; 4] {
    let mix = |from: u8, to: u8| (f32::from(from) * (1.0 - amount) + f32::from(to) * amount) as u8;
    [mix(base[0], overlay[0]), mix(base[1], overlay[1]), mix(base[2], overlay[2]), 255]
}

/// `rect` is `(left, top, right, bottom)`, clipped to the image.
pub(super) fn fill_rect(bytes: &mut [u8], image_width: u32, rect: (u32, u32, u32, u32), color: [u8; 4]) {
    let (left, top, right, bottom) = rect;
    if right <= left || bottom <= top {
        return;
    }
    let (left, columns) = (left as usize, (right.min(image_width) as usize).saturating_sub(left as usize));
    let rows = bytes.chunks_exact_mut(image_width as usize * 4).skip(top as usize).take((bottom - top) as usize);
    for row in rows {
        if let Some(pixels) = row.as_chunks_mut::<4>().0.get_mut(left..left + columns) {
            pixels.fill(color);
        }
    }
}

pub(super) fn item_color(item: &LayoutItem) -> [u8; 4] {
    let [red, green, blue] = match item.kind {
        NodeKind::File => item.category.color(),
        NodeKind::Directory => item.category.color().map(|channel| (f32::from(channel) * DIRECTORY_BRIGHTNESS) as u8),
        NodeKind::Symlink | NodeKind::Inaccessible => NEUTRAL_ITEM,
    };
    [red, green, blue, 255]
}

pub(super) fn tile_color(item: &LayoutItem, index: usize, settings: &RenderSettings) -> [u8; 4] {
    let color = item_color(item);
    let faded = settings
        .highlight
        .as_ref()
        .is_some_and(|mask| item.kind == NodeKind::File && !mask.get(index).copied().unwrap_or(false));
    if !faded {
        return color;
    }
    let background = if settings.dark_theme { [38, 38, 38, 255] } else { [232, 232, 232, 255] };
    blend(color, background, FADED_AMOUNT)
}

pub(super) fn scale_color(color: [u8; 4], factor: f32) -> [u8; 4] {
    let [red, green, blue, alpha] = color;
    [(f32::from(red) * factor) as u8, (f32::from(green) * factor) as u8, (f32::from(blue) * factor) as u8, alpha]
}
