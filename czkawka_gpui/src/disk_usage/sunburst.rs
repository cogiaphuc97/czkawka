//! Rasteriser for the sunburst layout, with supersampled antialiasing.

use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};

use czkawka_core::tools::disk_usage::layout::{Layout, SUNBURST_CENTER_RADIUS, Shape};
use rayon::iter::{ParallelBridge, ParallelIterator};

use super::RenderSettings;
use super::paint::tile_color;

pub(super) struct Ring {
    /// `(start_angle, end_angle, item index)`, ordered by start angle.
    arcs: Vec<(f32, f32, usize)>,
}

pub(super) struct SunburstSampler {
    rings: Vec<Ring>,
    radius_px: f32,
}

impl SunburstSampler {
    pub(super) fn new(layout: &Layout, levels: usize, radius_px: f32) -> Self {
        let mut rings = (0..levels).map(|_| Ring { arcs: Vec::new() }).collect::<Vec<_>>();
        for (index, item) in layout.items.iter().enumerate() {
            if let (Shape::Arc { start_angle, end_angle, .. }, Some(ring)) = (item.shape, rings.get_mut(usize::from(item.depth))) {
                ring.arcs.push((start_angle, end_angle, index));
            }
        }
        Self { rings, radius_px }
    }

    /// Depth of the ring a point lies in, with where that ring starts and ends as shares of the radius.
    fn ring_at(&self, unit_distance: f32) -> (usize, f32, f32) {
        let levels = self.rings.len();
        if levels < 2 || unit_distance < SUNBURST_CENTER_RADIUS {
            return (0, 0.0, SUNBURST_CENTER_RADIUS);
        }
        let thickness = (1.0 - SUNBURST_CENTER_RADIUS) / (levels - 1) as f32;
        let depth = (((unit_distance - SUNBURST_CENTER_RADIUS) / thickness) as usize + 1).min(levels - 1);
        (
            depth,
            SUNBURST_CENTER_RADIUS + (depth - 1) as f32 * thickness,
            SUNBURST_CENTER_RADIUS + depth as f32 * thickness,
        )
    }

    /// Item under a point given relative to the centre, in pixels; arcs are inset a little so that neighbours get a thin gap.
    /// The centre stays empty, its place is taken by text drawn over the chart.
    fn item_at(&self, dx: f32, dy: f32) -> Option<usize> {
        self.locate(dx, dy).item
    }

    /// The item under a point, and how far in pixels the point is from anything that would change the answer;
    /// `0.0` when that is not known, so the caller has to check the neighbourhood itself.
    fn locate(&self, dx: f32, dy: f32) -> Located {
        let unknown = |item| Located { item, margin_px: 0.0 };
        let distance = dx.hypot(dy);
        let unit_distance = distance / self.radius_px;
        if unit_distance >= 1.0 {
            return Located {
                item: None,
                margin_px: distance - self.radius_px,
            };
        }
        let (depth, ring_start, ring_end) = self.ring_at(unit_distance);
        if depth == 0 {
            return Located {
                item: None,
                margin_px: ring_end * self.radius_px - distance,
            };
        }
        let from_ring_edge = ((unit_distance - ring_start).min(ring_end - unit_distance)) * self.radius_px;
        if from_ring_edge < GAP_PX / 2.0 {
            return unknown(None);
        }
        let angle = dx.atan2(-dy).rem_euclid(TAU);
        let Some(ring) = self.rings.get(depth) else { return unknown(None) };
        let Some(candidate) = ring.arcs.partition_point(|(start, _, _)| *start <= angle).checked_sub(1) else {
            return unknown(None);
        };
        let Some(&(start, end, item_index)) = ring.arcs.get(candidate) else {
            return unknown(None);
        };
        let (from_start, to_end) = ((angle - start) * distance, (end - angle) * distance);
        if !(angle < end && from_start >= GAP_PX / 2.0 && to_end >= GAP_PX / 2.0) {
            return unknown(None);
        }
        let margin_px = (from_ring_edge - GAP_PX / 2.0).min(from_start - GAP_PX / 2.0).min(to_end - GAP_PX / 2.0);
        Located {
            item: Some(item_index),
            margin_px: if distance < MIN_FAST_PATH_RADIUS_PX { 0.0 } else { margin_px },
        }
    }
}

pub(super) struct Located {
    item: Option<usize>,
    margin_px: f32,
}

/// Offsets of the samples used to estimate how much of a pixel an item covers, in pixels from its centre.
pub(super) const CORNER_OFFSET: f32 = 0.35;
pub(super) const SUPERSAMPLE_STEPS: u32 = 4;
pub(super) const GAP_PX: f32 = 1.0;
/// Farthest a sample of the pixel lies from its centre.
pub(super) const SAMPLE_REACH_PX: f32 = CORNER_OFFSET * std::f32::consts::SQRT_2;
/// A pixel at least this far from every edge has the same item at all its samples. The margin is measured along the radius
/// and at the radius of the pixel, a little more than the reach covers the sample being at a slightly different radius.
pub(super) const SAFE_MARGIN_PX: f32 = SAMPLE_REACH_PX + 0.25;
/// Close to the centre the arcs are so short that the margin above is not a reliable bound.
pub(super) const MIN_FAST_PATH_RADIUS_PX: f32 = 16.0;

pub(super) fn draw_sunburst(bytes: &mut [u8], layout: &Layout, settings: &RenderSettings, is_current: &(dyn Fn() -> bool + Sync)) -> bool {
    let geometry = settings.geometry;
    let (left, top, side, _) = geometry.drawing_area();
    let radius_px = side as f32 / 2.0;
    let sampler = SunburstSampler::new(layout, settings.levels.max(1), radius_px);
    let center = (left as f32 + radius_px, top as f32 + radius_px);
    let image_width = geometry.width as usize;
    let colors = |index: usize| layout.items.get(index).map(|item| tile_color(item, index, settings));

    let first_row = top as usize;
    let rows = bytes.chunks_exact_mut(image_width * 4).skip(first_row).take(side as usize);
    let stale = AtomicBool::new(false);
    rows.enumerate().par_bridge().for_each(|(offset, row)| {
        if stale.load(Ordering::Relaxed) {
            return;
        }
        if offset % 16 == 0 && !is_current() {
            stale.store(true, Ordering::Relaxed);
            return;
        }
        let dy = (first_row + offset) as f32 + 0.5 - center.1;
        for (column_index, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate().skip(left as usize).take(side as usize) {
            let dx = column_index as f32 + 0.5 - center.0;
            if let Some(color) = antialiased_pixel(&sampler, (dx, dy), &colors) {
                pixel.copy_from_slice(&color);
            }
        }
    });
    !stale.load(Ordering::Relaxed)
}

/// `None` means nothing is drawn in the pixel. On an edge the pixel keeps the colour of what covers it and gets transparent
/// in proportion to how much of it is empty, so it blends with the background of the window in any theme.
pub(super) fn antialiased_pixel(sampler: &SunburstSampler, (dx, dy): (f32, f32), colors: &dyn Fn(usize) -> Option<[u8; 4]>) -> Option<[u8; 4]> {
    let located = sampler.locate(dx, dy);
    if located.margin_px > SAFE_MARGIN_PX {
        return located.item.and_then(colors);
    }
    exact_antialiased_pixel(sampler, (dx, dy), colors)
}

/// Looks at the corners of the pixel to find out whether it lies on an edge; the slow path that decides the result.
pub(super) fn exact_antialiased_pixel(sampler: &SunburstSampler, (dx, dy): (f32, f32), colors: &dyn Fn(usize) -> Option<[u8; 4]>) -> Option<[u8; 4]> {
    let center = sampler.item_at(dx, dy);
    let corners_agree = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
        .iter()
        .all(|(x, y)| sampler.item_at(dx + x * CORNER_OFFSET, dy + y * CORNER_OFFSET) == center);
    if corners_agree {
        return center.and_then(colors);
    }

    let samples = SUPERSAMPLE_STEPS * SUPERSAMPLE_STEPS;
    let mut sum = [0_u32; 3];
    let mut covered = 0_u32;
    for step_y in 0..SUPERSAMPLE_STEPS {
        for step_x in 0..SUPERSAMPLE_STEPS {
            let offset = |step: u32| (step as f32 + 0.5) / SUPERSAMPLE_STEPS as f32 - 0.5;
            if let Some(color) = sampler.item_at(dx + offset(step_x), dy + offset(step_y)).and_then(colors) {
                sum.iter_mut().zip(color).for_each(|(total, channel)| *total += u32::from(channel));
                covered += 1;
            }
        }
    }
    if covered == 0 {
        return None;
    }
    let [red, green, blue] = sum.map(|total| (total / covered) as u8);
    Some([red, green, blue, (covered * 255 / samples) as u8])
}
