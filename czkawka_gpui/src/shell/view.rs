//! The shell window: a sidebar with one entry per tab, the view of the active tab,
//! and a bottom bar with the scan progress and the Stop button.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::Button;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::progress::Progress as ProgressBar;
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window, div,
    px,
};

use super::disk_view::DiskView;
use super::tool_view::ToolView;
use super::{ScanPoll, Shell, ToolContext, tab_icon, tab_title};
use crate::columns::table_columns;
use crate::flk;
use crate::scan::ScanHandle;
use crate::tabs::{ALL_TABS, ActiveTab};

/// How often the running scan is asked for its progress.
pub const SCAN_POLL_INTERVAL: Duration = Duration::from_millis(80);

/// Width of the sidebar in pixels.
pub const SIDEBAR_WIDTH: f32 = 208.0;
/// Height of the bottom bar in pixels.
pub const BOTTOM_BAR_HEIGHT: f32 = 40.0;

/// How long the view waits between two polls; tests set it to zero.
#[derive(Clone, Copy)]
pub struct PollInterval(pub Duration);

/// The content of one tab.
enum Page {
    /// A tool that lists its files in a table.
    Tool(Entity<ToolView>),
    /// A tab whose tool is not ported yet.
    Placeholder(Entity<TabView>),
    /// The disk usage chart.
    Disk(Entity<DiskView>),
}

/// The placeholder of a tab whose tool is not ported yet.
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
    pages: Vec<Page>,
    /// The scan that runs; `None` when nothing runs or a newer scan replaced it.
    scan: Option<ScanHandle>,
    poll_interval: PollInterval,
}

impl ShellView {
    pub fn new(shell: Shell, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_poll_interval(shell, PollInterval(SCAN_POLL_INTERVAL), window, cx)
    }

    /// Same as [`Self::new`], with the interval between two polls of the scan set by the caller.
    pub fn with_poll_interval(shell: Shell, poll_interval: PollInterval, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_theme(shell, poll_interval, false, window, cx)
    }

    /// Same as [`Self::with_poll_interval`], for a window drawn in the dark theme.
    pub fn with_theme(shell: Shell, poll_interval: PollInterval, dark: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pages = ALL_TABS
            .iter()
            .map(|tab| {
                let page = if *tab == ActiveTab::DiskUsage {
                    Page::Disk(cx.new(|_| DiskView::new(dark)))
                } else if table_columns(*tab).is_some() {
                    Page::Tool(cx.new(|cx| {
                        ToolView::new(
                            *tab,
                            ToolContext {
                                settings: shell.settings.clone(),
                                shared_models: Arc::clone(&shell.shared_models),
                            },
                            window,
                            cx,
                        )
                    }))
                } else {
                    Page::Placeholder(cx.new(|_| TabView { tab: *tab }))
                };
                (page, *tab)
            })
            .collect::<Vec<_>>();
        let pages = pages.into_iter().map(|(page, _)| page).collect();
        let view = Self {
            shell,
            pages,
            scan: None,
            poll_interval,
        };
        // A headless screenshot run cannot click; it asks for the scan with this variable.
        if crate::screenshot_var("CZKAWKA_GPUI_AUTO_SCAN").is_some() {
            cx.defer_in(window, |_, window, cx| Self::start_scan_after_layout(window, cx));
        }
        view
    }

    /// Starts the scan once the window drew its first frame, so the table exists to receive it.
    fn start_scan_after_layout(window: &Window, cx: &Context<Self>) {
        let view = cx.entity().downgrade();
        window.on_next_frame(move |_: &mut Window, cx: &mut App| {
            if let Err(error) = view.update(cx, |view, cx| view.start_scan(cx)) {
                log::warn!("The automatic scan was dropped because the shell view is gone: {error}");
            }
        });
    }

    /// The view of the active tab, when it is a tool with a table.
    pub fn active_tool(&self) -> Option<Entity<ToolView>> {
        let index = ALL_TABS.iter().position(|tab| *tab == self.shell.active_tab)?;
        match self.pages.get(index)? {
            Page::Tool(view) => Some(view.clone()),
            Page::Placeholder(_) | Page::Disk(_) => None,
        }
    }

    /// The scan that runs.
    #[must_use]
    pub fn running_scan(&self) -> Option<&ScanHandle> {
        self.scan.as_ref()
    }

    /// The page of the active tab, as an element.
    fn active_page(&self) -> Option<gpui_kit::AnyElement> {
        let index = ALL_TABS.iter().position(|tab| *tab == self.shell.active_tab)?;
        match self.pages.get(index)? {
            Page::Tool(view) => Some(view.clone().into_any_element()),
            Page::Placeholder(view) => Some(view.clone().into_any_element()),
            Page::Disk(view) => Some(view.clone().into_any_element()),
        }
    }

    /// Starts the scan of the active tab and keeps asking it for its progress.
    fn start_scan(&mut self, cx: &mut Context<Self>) {
        let Some(handle) = self.shell.start() else {
            return;
        };
        self.scan = Some(handle);
        cx.notify();
        let interval = self.poll_interval;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(interval.0).await;
                let keep_polling = this.update(cx, |view, cx| view.poll_scan(cx)).unwrap_or(false);
                if !keep_polling {
                    break;
                }
            }
        })
        .detach();
    }

    /// Asks the running scan what it reported. `false` when the scan ended and polling stops.
    fn poll_scan(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(handle) = self.scan.clone() else {
            return false;
        };
        let tab = handle.tab;
        match self.shell.poll(&handle) {
            ScanPoll::Running => true,
            ScanPoll::Finished(outcome) => {
                self.scan = None;
                self.show_outcome(tab, &outcome, cx);
                false
            }
            ScanPoll::Lost => {
                self.scan = None;
                log::warn!("The scan of {tab:?} ended without a result");
                cx.notify();
                false
            }
        }
    }

    fn show_outcome(&self, tab: ActiveTab, outcome: &crate::scan::ScanOutcome, cx: &mut Context<Self>) {
        if tab != self.shell.active_tab {
            return;
        }
        let index = ALL_TABS.iter().position(|candidate| *candidate == tab);
        match index.and_then(|index| self.pages.get(index)) {
            Some(Page::Disk(view)) => {
                view.update(cx, |view, cx| view.show_outcome(outcome, cx));
            }
            Some(Page::Tool(view)) => {
                view.update(cx, |view, cx| view.show_outcome(outcome, cx));
            }
            _ => {}
        }
        cx.notify();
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
            .min_w_0()
            .px(px(12.))
            .gap(px(8.))
            .border_t_1()
            .border_color(cx.theme().border);
        if self.shell.scanning {
            let progress = &self.shell.progress;
            // The stage name from the core already carries the counts.
            let text = if progress.step_name.is_empty() {
                flk!("scan_button")
            } else {
                progress.step_name.clone()
            };
            bar = bar
                // A narrow window shares the little room left of the Stop button between the bar and the text.
                .child(ProgressBar::new("scan-progress").value(progress.fraction()).flex_1().max_w(px(240.)))
                .child(div().flex_1().min_w_0().truncate().text_size(px(12.)).text_color(cx.theme().muted_foreground).child(text))
                .child(Button::new("stop-scan").label(flk!("stop_button")).on_click(cx.listener(|view, _, _, cx| {
                    view.shell.request_stop();
                    cx.notify();
                })));
        } else if crate::scan::supports(self.shell.active_tab) {
            bar = bar.child(
                Button::new("start-scan")
                    .label(flk!("scan_button"))
                    .on_click(cx.listener(|view, _, _, cx| view.start_scan(cx))),
            );
        }
        bar
    }
}

impl Render for ShellView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The title bar of the kit moves the window when it is dragged.
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(gpui_kit::component::TitleBar::new().child(div().child(tab_title(self.shell.active_tab))))
            .child(
                h_flex().flex_1().min_h_0().child(self.sidebar(cx)).child(
                    v_flex()
                        .flex_1()
                        .h_full()
                        .min_w_0()
                        .child(div().flex_1().min_h_0().children(self.active_page()))
                        .child(self.bottom_bar(cx)),
                ),
            )
    }
}
