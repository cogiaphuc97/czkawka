//! The view of one tool that lists files: its toolbar, the sentence about the last scan, and the
//! table with a selection column, sortable headers and one row per file.

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::table::{Column, ColumnSort, DataTable, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, WeakEntity, Window, div, px};

use super::results::{Results, SharedRows};
use super::thumbnails::{Thumbnails, decode};
#[cfg(feature = "audio")]
use crate::audio::Transport;
use crate::columns::{self, ColumnSpec};
use crate::file_actions::delete::remove_files;
use crate::flk;
use crate::rows::PlainRow;
use crate::scan::ScanOutcome;
use crate::sort::Order;
use crate::tabs::ActiveTab;

/// What the user is asked to confirm: removing the ticked files for good, or to the trash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    Delete,
    Trash,
}

pub struct ToolView {
    pub tab: ActiveTab,
    pub results: Results,
    table: Entity<TableState<ToolDelegate>>,
    /// Set while the view asks whether to remove the ticked files.
    confirming: Option<Removal>,
    /// The image comparison, while it is open instead of the table.
    compare: Option<Entity<crate::compare::view::CompareView>>,
    /// Plays the ticked music file; created on the first Play.
    #[cfg(feature = "audio")]
    audio: Transport,
}

impl ToolView {
    pub fn new(tab: ActiveTab, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let specs = columns::table_columns(tab).unwrap_or_else(|| panic!("{tab:?} has no table"));
        let results = Results::default();
        let rows = Rc::clone(&results.rows);
        let view = cx.entity().downgrade();
        let delegate = ToolDelegate {
            tab,
            specs,
            rows,
            view,
            thumbnails: Thumbnails::default(),
        };
        let table = cx.new(|cx| TableState::new(delegate, window, cx));
        Self {
            tab,
            results,
            table,
            confirming: None,
            compare: None,
            #[cfg(feature = "audio")]
            audio: Transport::open(),
        }
    }

    /// Shows the outcome of a scan in place of the previous one.
    pub fn show_outcome(&mut self, outcome: &ScanOutcome, cx: &mut Context<Self>) {
        self.results = Results::from_outcome(outcome);
        self.table.update(cx, |table, cx| {
            table.delegate_mut().rows = Rc::clone(&self.results.rows);
            table.refresh(cx);
        });
        self.confirming = None;
        self.compare = None;
        // A headless screenshot run cannot click Compare; it asks with this variable.
        if std::env::var_os("CZKAWKA_GPUI_COMPARE").is_some() {
            self.open_compare(cx);
        }
    }

    /// Opens the image comparison on the first group of the results.
    fn open_compare(&mut self, cx: &mut Context<Self>) {
        let rows = self.rows();
        let groups = crate::compare::logic::Groups::from_rows(self.tab, &rows);
        if groups.position().1 == 0 {
            self.results.notice = flk!("compare_no_groups");
            cx.notify();
            return;
        }
        let compare = cx.new(|cx| crate::compare::view::CompareView::new(groups, cx));
        let view = cx.entity().downgrade();
        compare.update(cx, |compare, _| {
            compare.on_close(move |_, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.compare = None;
                    cx.notify();
                });
            });
        });
        self.compare = Some(compare);
        cx.notify();
    }

    /// The rows of the last scan.
    fn rows(&self) -> Vec<PlainRow> {
        self.results.rows.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    fn set_checked(&self, index: usize, checked: bool, cx: &mut Context<Self>) {
        self.results.set_checked(index, checked);
        cx.notify();
    }

    fn set_all(&self, checked: bool, cx: &mut Context<Self>) {
        self.results.set_all(checked);
        cx.notify();
    }

    /// Asks whether to remove the ticked files, or explains that none is ticked.
    fn ask_removal(&mut self, removal: Removal, cx: &mut Context<Self>) {
        let count = self.results.checked_count();
        if count == 0 {
            self.results.notice = flk!("rust_no_files_deleted");
        } else {
            self.confirming = Some(removal);
        }
        cx.notify();
    }

    /// Removes the ticked files on a worker thread and reports what was done.
    fn confirm_removal(&mut self, cx: &Context<Self>) {
        let Some(removal) = self.confirming.take() else {
            return;
        };
        let paths = self.results.checked_paths(self.tab);
        let to_trash = removal == Removal::Trash;
        cx.spawn(async move |this, cx| {
            let stop_flag = Arc::new(AtomicBool::new(false));
            let removal = cx.background_executor().spawn(async move { remove_files(&paths, to_trash, false, &stop_flag) }).await;
            if let Err(error) = this.update(cx, |view, cx| view.removal_finished(&removal, cx)) {
                log::warn!("The removal report was dropped because the tool view is gone: {error}");
            }
        })
        .detach();
    }

    fn removal_finished(&mut self, removal: &crate::file_actions::delete::Removal, cx: &mut Context<Self>) {
        let deleted = removal.removed.len();
        let failed = removal.failed.len();
        let total = deleted + failed;
        self.results.notice = flk!("rust_delete_summary", deleted = deleted, failed = failed, total = total);
        for (path, reason) in &removal.failed {
            log::warn!("{} was not removed: {reason}", path.display());
        }
        self.results.forget(self.tab, &removal.removed);
        cx.notify();
    }

    /// Plays the first ticked music file, or stops it when it plays.
    #[cfg(feature = "audio")]
    fn toggle_play(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.results.checked_paths(self.tab).into_iter().next() else {
            self.results.notice = flk!("rust_no_files_deleted");
            cx.notify();
            return;
        };
        if self.audio.playing() == Some(path.as_path()) {
            self.audio.stop();
            self.results.notice = String::new();
        } else {
            self.results.notice = self.audio.play(&path).err().unwrap_or_default();
        }
        cx.notify();
    }

    /// The Play and Stop buttons of the music tool.
    #[cfg(feature = "audio")]
    fn play_buttons(&self, cx: &Context<Self>) -> Vec<gpui_kit::AnyElement> {
        if self.tab != ActiveTab::SimilarMusic {
            return Vec::new();
        }
        let playing = self.audio.playing().is_some();
        vec![
            Button::new("play")
                .ghost()
                .label(if playing { flk!("stop_button") } else { flk!("play_button") })
                .on_click(cx.listener(|view, _, _, cx| view.toggle_play(cx)))
                .into_any_element(),
        ]
    }

    /// No Play button: this build has no audio output.
    #[cfg(not(feature = "audio"))]
    fn play_buttons(&self, _: &Context<Self>) -> Vec<gpui_kit::AnyElement> {
        Vec::new()
    }

    fn toolbar(&self, cx: &Context<Self>) -> impl IntoElement {
        let mut bar = h_flex().w_full().flex_shrink_0().items_center().gap(px(8.)).px(px(12.)).py(px(8.));
        match self.confirming {
            Some(removal) => {
                let count = self.results.checked_count();
                let label = match removal {
                    Removal::Delete => flk!("rust_delete_confirmation_number_simple", items = count),
                    Removal::Trash => flk!("rust_trash_confirmation_number_simple", items = count),
                };
                bar = bar
                    .child(div().child(label))
                    .child(
                        Button::new("confirm-removal")
                            .danger()
                            .label(flk!("ok_button"))
                            .on_click(cx.listener(|view, _, _, cx| view.confirm_removal(cx))),
                    )
                    .child(Button::new("cancel-removal").label(flk!("cancel_button")).on_click(cx.listener(|view, _, _, cx| {
                        view.confirming = None;
                        cx.notify();
                    })));
            }
            None => {
                bar = bar
                    .child(
                        Button::new("select-all")
                            .ghost()
                            .label(flk!("selection_all"))
                            .on_click(cx.listener(|view, _, _, cx| view.set_all(true, cx))),
                    )
                    .child(
                        Button::new("deselect-all")
                            .ghost()
                            .label(flk!("selection_deselect_all"))
                            .on_click(cx.listener(|view, _, _, cx| view.set_all(false, cx))),
                    )
                    .children(self.play_buttons(cx))
                    .children((self.tab == ActiveTab::SimilarImages && self.compare.is_none()).then(|| {
                        Button::new("compare")
                            .ghost()
                            .label(flk!("compare_button"))
                            .on_click(cx.listener(|view, _, _, cx| view.open_compare(cx)))
                            .into_any_element()
                    }))
                    .child(div().flex_1())
                    .child(
                        Button::new("delete")
                            .danger()
                            .label(flk!("delete_button"))
                            .on_click(cx.listener(|view, _, _, cx| view.ask_removal(Removal::Delete, cx))),
                    )
                    .child(
                        Button::new("trash")
                            .label(flk!("trash_button"))
                            .on_click(cx.listener(|view, _, _, cx| view.ask_removal(Removal::Trash, cx))),
                    );
            }
        }
        bar
    }

    /// The sentence about the last scan, then the last notice, when there is one.
    fn status(&self, cx: &Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let stopped = if self.results.stopped { format!(" {}", flk!("stop_text")) } else { String::new() };
        v_flex()
            .w_full()
            .flex_shrink_0()
            .px(px(12.))
            .py(px(4.))
            .gap(px(2.))
            .child(
                div()
                    .line_height(gpui_kit::rems(1.25))
                    .text_size(px(12.))
                    .text_color(muted)
                    .child(gpui_kit::StyledText::new(format!("{}{stopped}", self.results.summary))),
            )
            .children((!self.results.notice.is_empty()).then(|| div().text_size(px(12.)).text_color(muted).child(gpui_kit::StyledText::new(self.results.notice.clone()))))
    }
}

impl Render for ToolView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex().size_full().min_h_0().child(self.toolbar(cx)).child(self.status(cx)).child(match &self.compare {
            Some(compare) => div().flex_1().min_h_0().child(compare.clone()),
            None => div().flex_1().min_h_0().child(DataTable::new(&self.table).stripe(false)),
        })
    }
}

/// Gives the table its columns and cells, and sorts the rows when a header is clicked.
pub struct ToolDelegate {
    tab: ActiveTab,
    specs: Vec<ColumnSpec>,
    rows: SharedRows,
    view: WeakEntity<ToolView>,
    thumbnails: Thumbnails,
}

impl ToolDelegate {
    fn rows(&self) -> Vec<PlainRow> {
        self.rows.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }
}

impl TableDelegate for ToolDelegate {
    fn columns_count(&self, _: &App) -> usize {
        self.specs.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.read().unwrap_or_else(|poisoned| poisoned.into_inner()).len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        let Some(spec) = self.specs.get(col_ix) else {
            return Column::new("missing", "");
        };
        let column = Column::new(spec.key, columns::header(*spec));
        // The selection and thumbnail columns have nothing to sort by.
        let column = if col_ix >= columns::text_offset(self.tab) { column.sortable() } else { column };
        let column = match spec.width {
            Some(width) => column.width(px(width)),
            None => column.min_width(px(240.)),
        };
        if spec.right_aligned { column.text_right() } else { column }
    }

    fn perform_sort(&mut self, col_ix: usize, sort: ColumnSort, _: &mut Window, cx: &mut Context<TableState<Self>>) {
        let order = match sort {
            ColumnSort::Ascending => Order::Ascending,
            ColumnSort::Descending => Order::Descending,
            ColumnSort::Default => return,
        };
        // The kit cycles descending, ascending, none; the rows stay as they are for "none".
        if sort == ColumnSort::Default {
            return;
        }
        let results = Results::with_rows(Rc::clone(&self.rows));
        // Column 0 is the selection; the text columns count from 1 without the selection column.
        let sort_column = col_ix + 1 - columns::text_offset(self.tab);
        if let Err(error) = results.sort(self.tab, sort_column, order) {
            log::warn!("The rows were not sorted: {error}");
        }
        let _ = cx.weak_entity().update(cx, |table, cx| table.refresh(cx));
    }

    fn render_td(&mut self, row_ix: usize, col_ix: usize, _window: &mut Window, cx: &mut Context<TableState<Self>>) -> impl IntoElement {
        if col_ix == 0 {
            let checked = self.rows.read().unwrap_or_else(|poisoned| poisoned.into_inner()).get(row_ix).is_some_and(|row| row.checked);
            let view = self.view.clone();
            return Checkbox::new(("row-check", row_ix))
                .checked(checked)
                .on_click(move |checked: &bool, window: &mut Window, cx: &mut App| {
                    if let Err(error) = view.update(cx, |view, cx| view.set_checked(row_ix, *checked, cx)) {
                        log::warn!("The tick was dropped because the tool view is gone: {error}");
                    }
                    window.refresh();
                })
                .into_any_element();
        }
        let row = self.rows().get(row_ix).cloned();
        if columns::is_thumbnail_column(self.tab, col_ix) {
            return self.thumbnail_cell(row.as_ref(), cx);
        }
        let text = row.as_ref().and_then(|row| columns::cell_text_in(self.tab, row, col_ix)).unwrap_or("").to_owned();
        // The line height of the kit's labels: with the window default this text came out slanted.
        div().line_height(gpui_kit::rems(1.25)).child(gpui_kit::StyledText::new(text)).into_any_element()
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &App) -> Option<SharedString> {
        let rows = self.rows();
        let text = rows.get(row_ix).and_then(|row| columns::cell_text_in(self.tab, row, col_ix))?;
        (!text.is_empty()).then(|| SharedString::from(text))
    }
}

impl ToolDelegate {
    /// The thumbnail cell: the image, or a grey placeholder while the file is decoded. Decoding
    /// runs off the UI thread; the table is refreshed when the image arrives.
    fn thumbnail_cell(&mut self, row: Option<&PlainRow>, cx: &Context<TableState<Self>>) -> gpui_kit::AnyElement {
        if let Some(path) = row.and_then(|row| columns::row_path(self.tab, row)) {
            if let Some(image) = self.thumbnails.get(&path) {
                // The layout of the thumbnail cells in `spike_table`, which drew on screen.
                return gpui_kit::component::h_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .child(gpui_kit::img(image).size(px(36.)))
                    .into_any_element();
            }
            if !self.thumbnails.is_loading(&path) && self.thumbnails.mark_loading(path.clone()) {
                let requested = path.clone();
                let decoded = cx.background_executor().spawn(async move { decode(&requested) });
                cx.spawn(async move |this, cx| {
                    let decoded = decoded.await;
                    let _ = this.update(cx, |table, cx| {
                        table.delegate_mut().thumbnails.store(path.clone(), decoded);
                        table.refresh(cx);
                        // Nothing else changed on screen, so ask for a frame. One per batch, when no
                        // decode is left, keeps eight images from asking for eight frames.
                        if table.delegate().thumbnails.in_flight() == 0 {
                            cx.refresh_windows();
                        }
                    });
                })
                .detach();
            }
        }
        gpui_kit::component::h_flex()
            .size_full()
            .items_center()
            .justify_center()
            .child(div().size(px(36.)).rounded(px(4.)).bg(cx.theme().muted))
            .into_any_element()
    }
}
