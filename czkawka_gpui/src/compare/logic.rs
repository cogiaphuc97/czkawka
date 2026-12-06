//! The rules of the image comparison: the four ways two images are put together, the groups a
//! user steps through, and where the divider of a split view stands. It holds no UI types, so
//! its rules are tested without a window.

use std::path::PathBuf;

use crate::rows::PlainRow;
use crate::tabs::ActiveTab;

/// How two images are shown together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Both images over each other, each at half opacity.
    Overlay,
    /// The pixels that differ, on black.
    Difference,
    /// The second image, with the differing pixels marked red.
    Highlight,
    /// The first image left and the second right of a movable divider.
    Split,
}

impl Mode {
    /// Every mode, in toolbar order.
    pub const ALL: [Self; 4] = [Self::Overlay, Self::Difference, Self::Highlight, Self::Split];

    /// The Fluent key of the mode's button.
    #[must_use]
    pub fn title_key(self) -> &'static str {
        match self {
            Self::Overlay => "compare_overlay",
            Self::Difference => "compare_difference",
            Self::Highlight => "compare_highlight",
            Self::Split => "compare_split",
        }
    }

    /// The next mode in toolbar order.
    #[must_use]
    pub fn next(self) -> Self {
        let index = Self::ALL.iter().position(|mode| *mode == self).unwrap_or(0);
        Self::ALL.get(index + 1).copied().unwrap_or(Self::Overlay)
    }
}

/// A pixel: red, green, blue and alpha, each 0 to 255.
pub type Pixel = [u8; 4];

/// Whether two pixels show the same color, give or take `tolerance` per channel.
#[must_use]
pub fn is_same(first: Pixel, second: Pixel, tolerance: u8) -> bool {
    first.iter().zip(second).take(3).all(|(one, other)| one.abs_diff(other) <= tolerance)
}

/// Compares two images of the same size pixel by pixel. The second image is cropped or padded
/// to the size of the first. Returns the composite and how many pixels differ.
///
/// - `Overlay`: the average of both pixels.
/// - `Difference`: black where the pixels are the same, the brighter difference elsewhere.
/// - `Highlight`: the second image, with every differing pixel red.
/// - `Split`: the first image left of the divider, the second right of it.
#[must_use]
pub fn compose(mode: Mode, first: &[Pixel], second: &[Pixel], width: u32, height: u32, divider: f32) -> (Vec<Pixel>, usize) {
    let mut composite = Vec::with_capacity((width * height) as usize);
    let mut changed = 0;
    let split_at = (divider.clamp(0.0, 1.0) * width as f32).round() as u32;
    for y in 0..height {
        for x in 0..width {
            let index = (y * width + x) as usize;
            let left = first.get(index).copied().unwrap_or([0, 0, 0, 255]);
            let right = second.get(index).copied().unwrap_or([0, 0, 0, 255]);
            let same = is_same(left, right, 0);
            changed += usize::from(!same);
            composite.push(match mode {
                Mode::Overlay => blend(left, right),
                Mode::Difference => difference(left, right),
                Mode::Highlight if same => right,
                Mode::Highlight => [255, 0, 0, 255],
                Mode::Split if x < split_at => left,
                Mode::Split => right,
            });
        }
    }
    (composite, changed)
}

fn blend(left: Pixel, right: Pixel) -> Pixel {
    let mut blended = left.iter().zip(right).map(|(one, other)| u16::midpoint(u16::from(*one), u16::from(other)) as u8);
    [
        blended.next().unwrap_or(0),
        blended.next().unwrap_or(0),
        blended.next().unwrap_or(0),
        blended.next().unwrap_or(255),
    ]
}

fn difference(left: Pixel, right: Pixel) -> Pixel {
    let mut channels = left.iter().zip(right).map(|(one, other)| one.abs_diff(other));
    [channels.next().unwrap_or(0), channels.next().unwrap_or(0), channels.next().unwrap_or(0), 255]
}

/// The groups of similar images, each the files of one group, and which one is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Groups {
    groups: Vec<Vec<PathBuf>>,
    current: usize,
}

impl Groups {
    /// The groups of the rows of a tool table: the files between two header rows.
    #[must_use]
    pub fn from_rows(tab: ActiveTab, rows: &[PlainRow]) -> Self {
        let mut groups = Vec::<Vec<PathBuf>>::new();
        for row in rows {
            if row.is_header() {
                groups.push(Vec::new());
            } else if let (Some(path), Some(group)) = (crate::columns::row_path(tab, row), groups.last_mut()) {
                group.push(path);
            }
        }
        Self::new(groups)
    }

    /// The groups in table order. Empty groups are left out.
    #[must_use]
    pub fn new(groups: Vec<Vec<PathBuf>>) -> Self {
        let groups = groups.into_iter().filter(|group| group.len() >= 2).collect();
        Self { groups, current: 0 }
    }

    /// The files of the group that is shown, or an empty slice without groups.
    #[must_use]
    pub fn current(&self) -> &[PathBuf] {
        self.groups.get(self.current).map_or(&[], Vec::as_slice)
    }

    /// The index of the shown group, counting from 1, and how many there are.
    #[must_use]
    pub fn position(&self) -> (usize, usize) {
        (self.current + 1, self.groups.len())
    }

    /// Steps to the previous group, around the end.
    pub fn previous(&mut self) {
        if !self.groups.is_empty() {
            self.current = (self.current + self.groups.len() - 1) % self.groups.len();
        }
    }

    /// Steps to the next group, around the end.
    pub fn next(&mut self) {
        if !self.groups.is_empty() {
            self.current = (self.current + 1) % self.groups.len();
        }
    }
}

/// Where the divider of the split view stands, as a share of the width from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Divider(f32);

impl Divider {
    /// A divider in the middle.
    #[must_use]
    pub const fn centre() -> Self {
        Self(0.5)
    }

    /// A divider at `x` pixels in an image `width` pixels wide.
    #[must_use]
    pub fn at(x: f32, width: f32) -> Self {
        if width <= 0.0 {
            return Self::centre();
        }
        Self((x / width).clamp(0.0, 1.0))
    }

    /// The share of the width left of the divider.
    #[must_use]
    pub fn position(self) -> f32 {
        self.0
    }

    /// Moves the divider by a drag: from `from_x` to `to_x` in an image `width` pixels wide.
    /// The divider stays inside the image.
    #[must_use]
    pub fn dragged(self, from_x: f32, to_x: f32, width: f32) -> Self {
        if width <= 0.0 {
            return self;
        }
        Self((self.0 + (to_x - from_x) / width).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing, reason = "tests read pixels by position")]

    use super::*;

    const RED: Pixel = [255, 0, 0, 255];
    const BLUE: Pixel = [0, 0, 255, 255];
    const BLACK: Pixel = [0, 0, 0, 255];

    fn image(width: u32, height: u32, pixel: Pixel) -> Vec<Pixel> {
        vec![pixel; (width * height) as usize]
    }

    /// A red image with one blue pixel in the top left corner.
    fn one_blue_pixel(width: u32, height: u32) -> Vec<Pixel> {
        let mut pixels = image(width, height, RED);
        pixels[0] = BLUE;
        pixels
    }

    #[test]
    fn identical_images_have_no_changed_pixels_in_every_mode() {
        let red = image(2, 2, RED);

        for mode in Mode::ALL {
            let (composite, changed) = compose(mode, &red, &red, 2, 2, 0.5);

            assert_eq!(changed, 0, "{mode:?}");
            assert_eq!(composite.len(), 4);
        }
    }

    #[test]
    fn one_different_pixel_is_counted_once_in_every_mode() {
        let red = image(2, 2, RED);
        let changed_image = one_blue_pixel(2, 2);

        for mode in Mode::ALL {
            let (_, changed) = compose(mode, &red, &changed_image, 2, 2, 0.5);

            assert_eq!(changed, 1, "{mode:?}");
        }
    }

    #[test]
    fn the_difference_image_is_black_where_the_images_agree() {
        let red = image(2, 2, RED);
        let changed_image = one_blue_pixel(2, 2);

        let (composite, _) = compose(Mode::Difference, &red, &changed_image, 2, 2, 0.5);

        assert_eq!(composite[0], [255, 0, 255, 255], "red against blue differs in red and blue");
        assert_eq!(composite[1], BLACK, "the other pixels agree");
    }

    #[test]
    fn the_overlay_shows_both_colors_halved() {
        let (composite, _) = compose(Mode::Overlay, &image(1, 1, RED), &image(1, 1, BLUE), 1, 1, 0.5);

        assert_eq!(composite, [[127, 0, 127, 255]]);
    }

    #[test]
    fn the_highlight_marks_the_differing_pixels_in_red() {
        let (composite, _) = compose(Mode::Highlight, &image(2, 2, RED), &image(2, 2, BLUE), 2, 2, 0.5);

        assert!(composite.iter().all(|pixel| *pixel == RED));
    }

    #[test]
    fn the_split_shows_the_first_image_left_of_the_divider_and_the_second_right_of_it() {
        let (composite, _) = compose(Mode::Split, &image(2, 1, RED), &image(2, 1, BLUE), 2, 1, 0.5);

        assert_eq!(composite, [RED, BLUE]);

        let (composite, _) = compose(Mode::Split, &image(2, 1, RED), &image(2, 1, BLUE), 2, 1, 1.0);
        assert_eq!(composite, [RED, RED], "a divider at the right edge shows only the first image");

        let (composite, _) = compose(Mode::Split, &image(2, 1, RED), &image(2, 1, BLUE), 2, 1, -0.3);
        assert_eq!(composite, [BLUE, BLUE], "a divider outside the image is clamped to the left edge");
    }

    #[test]
    fn an_image_of_another_size_is_padded_or_cropped_to_the_first() {
        let (composite, changed) = compose(Mode::Split, &image(2, 1, RED), &image(1, 1, BLUE), 2, 1, 0.0);

        assert_eq!(changed, 2, "the missing pixel of the second image counts as black, so it differs");
        assert_eq!(composite, [BLUE, BLACK]);
    }

    #[test]
    fn a_pixel_is_the_same_up_to_a_tolerance() {
        assert!(is_same([10, 10, 10, 255], [13, 10, 9, 255], 3));
        assert!(!is_same([10, 10, 10, 255], [14, 10, 10, 255], 3));
    }

    #[test]
    fn every_mode_has_a_title_key_and_comes_next_once() {
        for mode in Mode::ALL {
            let next = mode.next();
            assert_ne!(next, mode);
            assert!(!crate::i18n::LANGUAGE_LOADER.get(mode.title_key()).is_empty(), "{mode:?}");
        }
        assert_eq!(Mode::Split.next(), Mode::Overlay, "the modes form a circle");
    }

    fn groups() -> Groups {
        Groups::new(vec![vec!["a1".into(), "a2".into()], vec!["b1".into(), "b2".into()], vec!["c1".into(), "c2".into()]])
    }

    #[test]
    fn navigation_steps_through_the_groups_and_around_the_ends() {
        let mut groups = groups();
        assert_eq!(groups.current(), ["a1", "a2"].map(PathBuf::from));

        groups.next();
        assert_eq!(groups.position(), (2, 3));
        assert_eq!(groups.current()[0], PathBuf::from("b1"));

        groups.next();
        groups.next();
        assert_eq!(groups.position(), (1, 3), "after the last group comes the first");

        groups.previous();
        assert_eq!(groups.position(), (3, 3), "before the first group comes the last");
    }

    #[test]
    fn groups_with_one_image_are_skipped_and_no_groups_is_no_crash() {
        let groups = Groups::new(vec![vec!["alone".into()], vec!["a".into(), "b".into()]]);

        assert_eq!(groups.position(), (1, 1));
        assert_eq!(groups.current().len(), 2);

        let mut empty = Groups::new(Vec::new());
        empty.next();
        empty.previous();
        assert!(empty.current().is_empty());
        assert_eq!(empty.position(), (1, 0));
    }

    #[test]
    fn the_divider_follows_a_drag_and_stays_inside_the_image() {
        let start = Divider::centre();

        let moved = start.dragged(100., 150., 400.);

        assert!((moved.position() - 0.625).abs() < 1e-6, "50 pixels of 400 to the right");

        assert_eq!(moved.dragged(0., -4000., 400.).position(), 0.0, "dragged past the left edge");
        assert_eq!(moved.dragged(0., 4000., 400.).position(), 1.0, "dragged past the right edge");
        assert_eq!(start.dragged(0., 100., 0.), start, "an image without width cannot be dragged");

        assert!((Divider::at(100., 400.).position() - 0.25).abs() < 1e-6);
        assert_eq!(Divider::at(-5., 400.).position(), 0.0);
        assert_eq!(Divider::at(500., 400.).position(), 1.0);
        assert_eq!(Divider::at(10., 0.), Divider::centre());
    }

    #[test]
    fn the_groups_come_from_the_rows_between_the_headers() {
        let file = |name: &str| PlainRow::item((vec!["0".into(), "1 KiB".into(), "9x9".into(), name.into(), "/m".into(), "".into()], vec![0; 8]));
        let rows = vec![
            file("loose.png"),
            PlainRow::empty_header(),
            file("a1.png"),
            file("a2.png"),
            PlainRow::empty_header(),
            file("b1.png"),
            file("b2.png"),
        ];

        let groups = Groups::from_rows(ActiveTab::SimilarImages, &rows);

        assert_eq!(groups.position(), (1, 2));
        assert_eq!(
            groups.current(),
            [PathBuf::from("/m/a1.png"), PathBuf::from("/m/a2.png")].as_slice(),
            "a file before the first header belongs to no group"
        );
    }
}
