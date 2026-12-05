//! The shell window: a sidebar with one entry per tab, the view of the active tab,
//! and a bottom bar with the scan progress and the Stop button.

use gpui_kit::component::button::Button;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::progress::Progress as ProgressBar;
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window, div,
    px,
};

use super::{Shell, tab_icon, tab_title};
use crate::flk;
use crate::tabs::{ALL_TABS, ActiveTab};

/// Width of the sidebar in pixels.
pub const SIDEBAR_WIDTH: f32 = 208.0;
/// Height of the bottom bar in pixels.
pub const BOTTOM_BAR_HEIGHT: f32 = 40.0;

/// The content of one tab. Tools replace this placeholder as they are ported.
pub struct TabView {
    pub tab: ActiveTab,
}

impl Render for TabView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .p(px(16.))
            .child(div().text_size(px(20.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).child(tab_title(self.tab)))
    }
}

pub struct ShellView {
    pub shell: Shell,
    tab_views: Vec<Entity<TabView>>,
}

impl ShellView {
    pub fn new(shell: Shell, cx: &mut Context<Self>) -> Self {
        let tab_views = ALL_TABS.iter().map(|tab| cx.new(|_| TabView { tab: *tab })).collect();
        Self { shell, tab_views }
    }

    fn active_view(&self) -> Option<Entity<TabView>> {
        let index = ALL_TABS.iter().position(|tab| *tab == self.shell.active_tab);
        index.and_then(|index| self.tab_views.get(index)).cloned()
    }

    fn sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let weak = cx.entity().downgrade();
        let items = ALL_TABS.iter().enumerate().map(|(index, tab)| {
            let weak = weak.clone();
            ListItem::new(("sidebar-tab", index))
                .selected(*tab == self.shell.active_tab)
                .on_click(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    if let Err(error) = weak.update(cx, |view, cx| {
                        view.shell.select_tab(*tab);
                        cx.notify();
                    }) {
                        log::warn!("The sidebar click was dropped because the shell view is gone: {error}");
                    }
                    window.refresh();
                })
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(8.))
                        .child(Icon::default().path(tab_icon(*tab)))
                        .child(div().child(tab_title(*tab))),
                )
        });
        v_flex()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_shrink_0()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .id("sidebar")
                    .flex_1()
                    .min_h_0()
                    .overflow_scroll()
                    .child(v_flex().w_full().py(px(8.)).gap(px(2.)).children(items)),
            )
    }

    fn bottom_bar(&self, cx: &Context<Self>) -> impl IntoElement {
        let mut bar = h_flex()
            .h(px(BOTTOM_BAR_HEIGHT))
            .w_full()
            .flex_shrink_0()
            .items_center()
            .px(px(12.))
            .gap(px(8.))
            .border_t_1()
            .border_color(cx.theme().border);
        if self.shell.scanning {
            let progress = &self.shell.progress;
            let text = if progress.step_name.is_empty() {
                flk!("scan_button")
            } else {
                format!("{} {}/{}", progress.step_name, progress.current, progress.total)
            };
            bar = bar
                .child(ProgressBar::new("scan-progress").value(progress.fraction()).w(px(240.)))
                .child(div().text_size(px(12.)).text_color(cx.theme().muted_foreground).child(text))
                .child(Button::new("stop-scan").label(flk!("stop_button")).on_click(cx.listener(|view, _, _, cx| {
                    view.shell.request_stop();
                    cx.notify();
                })));
        }
        bar
    }
}

impl Render for ShellView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.sidebar(cx))
            .child(
                v_flex()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .child(div().flex_1().min_h_0().children(self.active_view()))
                    .child(self.bottom_bar(cx)),
            )
    }
}
