//! The image comparison view: one group of similar images, shown in one of four modes, with
//! Previous and Next to step through the groups and a divider to drag in the split view.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::gpui::prelude::FluentBuilder as _;
use gpui_kit::rems;
use gpui_kit::{
    App, Context, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Render, RenderImage, Styled as _,
    StyledImage as _, Window, canvas, div, img, px,
};

use super::logic::{Divider, Groups, Mode, Pixel, compose};
use crate::flk;
use crate::shell::thumbnails::render_image;

/// The longest side of the images shown; bigger files are scaled down when they are loaded.
const SHOWN_SIDE: u32 = 1024;

/// The pixels of a group: the first file, the second file, and their size.
type Pair = (Vec<Pixel>, Vec<Pixel>, u32, u32);

pub struct CompareView {
    groups: Groups,
    mode: Mode,
    divider: Divider,
    /// The pixels of the shown group once they are loaded.
    pair: Option<Pair>,
    image: Option<Arc<RenderImage>>,
    changed: usize,
    drag: Option<(f32, Divider)>,
    area_width: Rc<Cell<f32>>,
    on_close: Option<Box<dyn Fn(&mut Window, &mut App) + 'static>>,
}

impl CompareView {
    #[expect(clippy::needless_pass_by_ref_mut, reason = "the view is built through cx.new, which passes a mutable context")]
    pub fn new(groups: Groups, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            groups,
            mode: Mode::Split,
            divider: Divider::centre(),
            pair: None,
            image: None,
            changed: 0,
            drag: None,
            area_width: Rc::new(Cell::new(0.)),
            on_close: None,
        };
        view.load(cx);
        view
    }

    /// What runs when the user leaves the comparison.
    pub fn on_close(&mut self, on_close: impl Fn(&mut Window, &mut App) + 'static) {
        self.on_close = Some(Box::new(on_close));
    }

    /// The shown group, counting from 1, and how many there are.
    #[must_use]
    pub fn position(&self) -> (usize, usize) {
        self.groups.position()
    }

    /// How many pixels of the shown group differ.
    #[must_use]
    pub fn changed(&self) -> usize {
        self.changed
    }

    /// The mode shown.
    #[must_use]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Decodes the files of the shown group off the UI thread.
    fn load(&mut self, cx: &Context<Self>) {
        self.pair = None;
        self.image = None;
        let files: Vec<_> = self.groups.current().iter().take(2).cloned().collect();
        let load = cx.background_executor().spawn(async move {
            let (first_path, second_path) = (files.first()?, files.get(1)?);
            let first = load(first_path).ok()?;
            let second = load(second_path).ok()?;
            Some((first.0, second.0, first.1, first.2))
        });
        cx.spawn(async move |this, cx| {
            let loaded = load.await;
            let _ = this.update(cx, |view, cx| {
                if let Some(pair) = loaded {
                    view.show(pair, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Puts the pixels of the shown group together and draws them.
    fn show(&mut self, pair: Pair, cx: &mut Context<Self>) {
        let (first, second, width, height) = &pair;
        let (composite, changed) = compose(self.mode, first, second, *width, *height, self.divider.position());
        let bytes: Vec<u8> = composite.iter().flatten().copied().collect();
        let Some(image) = image::RgbaImage::from_raw(*width, *height, bytes) else {
            log::warn!("The compared images have no size");
            return;
        };
        self.pair = Some(pair);
        self.image = Some(render_image(image));
        self.changed = changed;
        cx.notify();
    }

    fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.redraw(cx);
    }

    fn set_divider(&mut self, divider: Divider, cx: &mut Context<Self>) {
        self.divider = divider;
        if self.mode == Mode::Split {
            self.redraw(cx);
        }
    }

    /// Puts the loaded pixels together again after the mode or the divider changed.
    fn redraw(&mut self, cx: &mut Context<Self>) {
        if let Some(pair) = self.pair.take() {
            self.show(pair, cx);
        }
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        if forward {
            self.groups.next();
        } else {
            self.groups.previous();
        }
        self.divider = Divider::centre();
        self.load(cx);
        cx.notify();
    }
}

/// Decodes one file and scales it to at most `SHOWN_SIDE` pixels on its longest side.
fn load(path: &Path) -> Result<(Vec<Pixel>, u32, u32), String> {
    let image = crate::shell::thumbnails::decode_sized(path, SHOWN_SIDE)?;
    let (width, height) = (image.width(), image.height());
    Ok((image.pixels().map(|pixel| pixel.0).collect(), width, height))
}

impl Render for CompareView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .size_full()
            .min_h_0()
            .child(self.toolbar(cx))
            .child(self.area(muted, cx))
            .children(self.pair.is_none().then(|| {
                div()
                    .line_height(rems(1.25))
                    .text_size(px(12.))
                    .text_color(muted)
                    .child(gpui_kit::StyledText::new(flk!("compare_loading")))
            }))
    }
}

impl CompareView {
    /// Close, Previous, the position, Next, one button per mode, and how many pixels differ.
    fn toolbar(&self, cx: &Context<Self>) -> impl IntoElement {
        let (current, total) = self.groups.position();
        let muted = cx.theme().muted_foreground;
        let label = |body: String| div().line_height(rems(1.25)).text_size(px(12.)).text_color(muted).child(gpui_kit::StyledText::new(body));
        let modes = Mode::ALL.into_iter().enumerate().map(|(index, mode)| {
            Button::new(("compare-mode", index))
                .ghost()
                .when(mode == self.mode, |button| button.primary())
                .label(crate::i18n::LANGUAGE_LOADER.get(mode.title_key()))
                .on_click(cx.listener(move |view, _, _, cx| view.set_mode(mode, cx)))
        });
        h_flex()
            .w_full()
            .flex_shrink_0()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .child(
                Button::new("compare-close")
                    .ghost()
                    .label(flk!("cancel_button"))
                    .on_click(cx.listener(|view, _, window, cx| view.close(window, cx))),
            )
            .child(
                Button::new("compare-previous")
                    .ghost()
                    .label(flk!("compare_previous"))
                    .on_click(cx.listener(|view, _, _, cx| view.step(false, cx))),
            )
            .child(label(format!("{current}/{total}")))
            .child(
                Button::new("compare-next")
                    .ghost()
                    .label(flk!("compare_next"))
                    .on_click(cx.listener(|view, _, _, cx| view.step(true, cx))),
            )
            .children(modes)
            .child(label(flk!("compare_changed_pixels", changed = self.changed)))
    }

    /// Tells the view that opened the comparison that the user leaves it.
    fn close(&self, window: &mut Window, cx: &mut App) {
        if let Some(on_close) = &self.on_close {
            on_close(window, cx);
        }
    }

    /// The image, with a divider the user drags in the split mode.
    fn area(&self, muted: gpui_kit::Hsla, cx: &Context<Self>) -> impl IntoElement {
        let area_width = Rc::clone(&self.area_width);
        let record_width = canvas(
            move |_, _, _| (),
            move |bounds, (), _, _| {
                area_width.set(f32::from(bounds.size.width));
            },
        );
        div()
            .id("compare-area")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .bg(muted)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, event: &MouseDownEvent, window, cx| {
                    // A click puts the divider under the pointer; the drag starts there.
                    if view.mode == Mode::Split {
                        let divider = Divider::at(f32::from(event.position.x), view.area_width.get());
                        view.drag = Some((f32::from(event.position.x), divider));
                        view.set_divider(divider, cx);
                    }
                    window.refresh();
                }),
            )
            .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, window, cx| {
                if let Some((start_x, start)) = view.drag {
                    view.set_divider(start.dragged(start_x, f32::from(event.position.x), view.area_width.get()), cx);
                }
                window.refresh();
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|view, _: &MouseUpEvent, _, _| view.drag = None))
            .child(record_width.absolute().size_full())
            .children(self.image.clone().map(|image| img(image).size_full().object_fit(gpui_kit::ObjectFit::Contain)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str) -> std::path::PathBuf {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../target")
            .join(format!("czkawka_gpui_compare_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn two_files_that_differ_in_one_pixel_show_one_changed_pixel() {
        let root = tree("one-pixel");
        let base = image::RgbImage::from_fn(40, 30, |x, y| image::Rgb([x as u8, y as u8, 7]));
        let mut changed = base.clone();
        changed.put_pixel(12, 9, image::Rgb([200, 100, 50]));
        base.save(root.join("a.png")).unwrap();
        changed.put_pixel(12, 9, image::Rgb([200, 100, 50]));
        changed.save(root.join("b.png")).unwrap();
        base.save(root.join("c.png")).unwrap();

        let first = load(&root.join("a.png")).unwrap();
        let second = load(&root.join("b.png")).unwrap();
        let same = load(&root.join("c.png")).unwrap();

        let (_, changed_count) = compose(Mode::Difference, &first.0, &second.0, first.1, first.2, 0.5);
        let (_, same_count) = compose(Mode::Difference, &first.0, &same.0, first.1, first.2, 0.5);

        assert_eq!(changed_count, 1, "one pixel of the files differs");
        assert_eq!(same_count, 0, "identical files have no changed pixel");
        let _ = std::fs::remove_dir_all(&root);
    }
}
