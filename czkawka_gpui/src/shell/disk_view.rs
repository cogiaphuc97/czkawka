//! The view of the disk usage tool: the chart of one directory, Back to its parent, the other
//! layout one click away, and the name of what is under the pointer.

use std::rc::Rc;
use std::sync::Arc;

use czkawka_core::tools::disk_usage::layout::LayoutKind;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement as _, Render, RenderImage, Styled as _, StyledImage as _,
    Window, canvas, div, img, px,
};

use crate::disk_usage::chart::{Chart, Click, Size};
use crate::disk_usage::{RenderSettings, render_chart};
use crate::flk;
use crate::scan::ScanOutcome;
use crate::shell::thumbnails::render_image;

/// Where the chart area is on screen, in window pixels: left, top, width, height.
#[derive(Clone, Copy, Default, PartialEq)]
struct Area {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl Area {
    /// A point of the window as a point of the chart, when it lies inside.
    fn point(&self, x: f32, y: f32) -> Option<(u32, u32)> {
        let (local_x, local_y) = (x - self.left, y - self.top);
        ((0.0..self.width).contains(&local_x) && (0.0..self.height).contains(&local_y)).then_some((local_x as u32, local_y as u32))
    }

    fn size(&self) -> Size {
        Size {
            width: self.width.max(1.0) as u32,
            height: self.height.max(1.0) as u32,
        }
    }
}

pub struct DiskView {
    chart: Option<Chart>,
    image: Option<Arc<RenderImage>>,
    dark: bool,
    /// The chart area, once the window laid it out.
    area: Rc<std::cell::Cell<Option<Area>>>,
    /// The name and size under the pointer.
    hovered: String,
    notice: String,
    /// Counts the drawings, so an old one is dropped when a newer one is asked for.
    generation: u64,
}

impl DiskView {
    /// A view without a scan, drawn in the dark theme when `dark`.
    #[must_use]
    pub fn new(dark: bool) -> Self {
        Self {
            chart: None,
            image: None,
            dark,
            area: Rc::new(std::cell::Cell::new(None)),
            hovered: String::new(),
            notice: String::new(),
            generation: 0,
        }
    }

    /// Shows the outcome of a scan.
    pub fn show_outcome(&mut self, outcome: &ScanOutcome, cx: &mut Context<Self>) {
        self.chart = outcome.chart.as_deref().cloned();
        self.notice = outcome.critical.clone().unwrap_or_default();
        self.hovered = String::new();
        self.image = None;
        self.redraw(cx);
    }

    fn area_changed(&mut self, area: Area, cx: &mut Context<Self>) {
        if let Some(chart) = &mut self.chart {
            chart.resize(area.size());
        }
        self.redraw(cx);
    }

    /// Draws the chart off the UI thread and asks for a frame when it is ready.
    fn redraw(&mut self, cx: &mut Context<Self>) {
        let Some(chart) = self.chart.clone() else {
            return;
        };
        let size = size_of(self.area.get());
        let dark = self.dark;
        self.generation += 1;
        let generation = self.generation;
        let drawn = cx.background_executor().spawn(async move {
            let settings = RenderSettings {
                geometry: chart.geometry(size),
                levels: 8,
                dark_theme: dark,
                nested_borders: true,
                highlight: None,
            };
            render_chart(chart.layout(), &settings, &|| true)
        });
        cx.spawn(async move |this, cx| {
            let image = drawn.await;
            let _ = this.update(cx, |view, cx| {
                if view.generation != generation {
                    return;
                }
                view.image = image.map(render_image);
                cx.refresh_windows();
            });
        })
        .detach();
        cx.notify();
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        if let Some(chart) = &mut self.chart
            && chart.back()
        {
            self.hovered = String::new();
            self.redraw(cx);
        }
    }

    fn toggle_layout(&mut self, cx: &mut Context<Self>) {
        if let Some(chart) = &mut self.chart {
            chart.toggle_kind();
            self.redraw(cx);
        }
    }

    fn point(&self, event_x: f32, event_y: f32) -> Option<(u32, u32)> {
        self.area.get()?.point(event_x, event_y)
    }

    fn hover(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        self.hovered = match (&self.chart, self.point(x, y)) {
            (Some(chart), Some((x, y))) => {
                let hovered = chart
                    .item_at(size_of(self.area.get()), x, y)
                    .and_then(|item| chart.index_of(item))
                    .and_then(|index| chart.describe(index));
                hovered.map_or_else(String::new, |(name, size)| format!("{name} ({size})"))
            }
            _ => String::new(),
        };
        cx.notify();
    }

    fn click(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let Some((x, y)) = self.point(x, y) else {
            return;
        };
        let descended = self.chart.as_mut().is_some_and(|chart| chart.click(size_of(self.area.get()), x, y) == Click::Descended);
        if descended {
            self.hovered = String::new();
            self.redraw(cx);
        }
    }

    /// The toolbar: Back, where the chart is, the other layout.
    fn toolbar(&self, cx: &Context<Self>) -> impl IntoElement {
        let inside = self.chart.as_ref().is_some_and(Chart::is_inside);
        let location = self.chart.as_ref().map_or_else(String::new, Chart::location);
        let other = match self.chart.as_ref().map(Chart::kind) {
            Some(LayoutKind::Sunburst) => flk!("disk_treemap"),
            _ => flk!("disk_sunburst"),
        };
        let muted = cx.theme().muted_foreground;
        let text = |body: String| {
            div()
                .line_height(gpui_kit::rems(1.25))
                .text_size(px(12.))
                .text_color(muted)
                .child(gpui_kit::StyledText::new(body))
        };
        h_flex()
            .w_full()
            .flex_shrink_0()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .child(
                Button::new("disk-back")
                    .ghost()
                    .disabled(!inside)
                    .label(flk!("disk_back"))
                    .on_click(cx.listener(|view, _, _, cx| view.back(cx))),
            )
            .child(text(location))
            .child(div().flex_1())
            .children(self.chart.is_some().then(|| {
                Button::new("disk-layout")
                    .ghost()
                    .label(other)
                    .on_click(cx.listener(|view, _, _, cx| view.toggle_layout(cx)))
                    .into_any_element()
            }))
    }
}

/// The size of the chart area, before the window laid it out a default.
fn size_of(area: Option<Area>) -> Size {
    area.map_or(Size { width: 640, height: 480 }, |area| area.size())
}

impl Render for DiskView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let area_cell = Rc::clone(&self.area);
        let view = cx.weak_entity();
        let record_area: AnyElement = canvas(
            move |_, _, _| (),
            move |bounds, (), _, cx| {
                let area = Area {
                    left: f32::from(bounds.origin.x),
                    top: f32::from(bounds.origin.y),
                    width: f32::from(bounds.size.width),
                    height: f32::from(bounds.size.height),
                };
                // The chart is laid out for this size; draw again when the area changes.
                if area_cell.replace(Some(area)) != Some(area) {
                    let _ = view.update(cx, |view, cx| view.area_changed(area, cx));
                }
            },
        )
        .absolute()
        .size_full()
        .into_any_element();
        let notice = (!self.notice.is_empty()).then(|| {
            div()
                .line_height(gpui_kit::rems(1.25))
                .text_size(px(12.))
                .text_color(muted)
                .child(gpui_kit::StyledText::new(self.notice.clone()))
        });
        let hovered = (!self.hovered.is_empty()).then(|| {
            div()
                .line_height(gpui_kit::rems(1.25))
                .text_size(px(12.))
                .text_color(muted)
                .child(gpui_kit::StyledText::new(self.hovered.clone()))
        });
        v_flex()
            .size_full()
            .min_h_0()
            .child(self.toolbar(cx))
            .children(notice)
            .child(children_area(self, record_area, cx))
            .child(div().px(px(12.)).py(px(4.)).children(hovered))
    }
}

/// The chart area with the image, the area recorder and the mouse handlers.
fn children_area(view: &DiskView, record_area: AnyElement, cx: &Context<DiskView>) -> AnyElement {
    let image = view.image.clone();
    div()
        .id("disk-area")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_hidden()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|view, event: &MouseDownEvent, window, cx| {
                view.click(f32::from(event.position.x), f32::from(event.position.y), cx);
                window.refresh();
            }),
        )
        .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, _, cx| {
            view.hover(f32::from(event.position.x), f32::from(event.position.y), cx);
        }))
        .child(record_area)
        .children(image.map(|image| img(image).size_full().object_fit(gpui_kit::ObjectFit::Contain)))
        .into_any_element()
}
