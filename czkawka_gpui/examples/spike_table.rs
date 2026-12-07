// Spike for milestone 0: a 100000-row table with a thumbnail cell in every row.
// The view scrolls itself from the first row to the last, measures the interval
// between frames and prints the result. Thumbnails are built on a background
// thread; the UI thread only references them.
// Run: cargo run -p czkawka_gpui --example spike_table --release

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::table::{Column, DataTable, TableDelegate, TableState};
use gpui_kit::component::{Sizable as _, Size, h_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, RenderImage, Styled as _, Window, WindowOptions, application, div, img, open_window, px,
};
use image::{Frame, RgbaImage};

const ROWS: usize = 100_000;
const THUMBNAILS: usize = 64;
/// Rows advanced per frame, so the whole table is crossed in about 600 frames.
const ROW_STEP: usize = 168;
/// Frames skipped before measuring, so font and atlas loading do not count.
const WARM_UP_FRAMES: usize = 30;

struct SpikeDelegate {
    rows: usize,
    thumbnails: Vec<Arc<RenderImage>>,
}

impl TableDelegate for SpikeDelegate {
    fn columns_count(&self, _: &App) -> usize {
        4
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        match col_ix {
            0 => Column::new("thumbnail", "").width(px(56.)).fixed_left(),
            1 => Column::new("name", "Name").min_width(px(240.)),
            2 => Column::new("size", "Size").width(px(110.)).text_right(),
            _ => Column::new("date", "Modified").width(px(170.)),
        }
    }

    fn render_td(&mut self, row_ix: usize, col_ix: usize, _: &mut Window, _: &mut Context<TableState<Self>>) -> impl IntoElement {
        let thumbnail = self.thumbnails.get(row_ix % self.thumbnails.len()).cloned();
        match col_ix {
            0 => h_flex()
                .size_full()
                .items_center()
                .justify_center()
                .children(thumbnail.map(|thumbnail| img(thumbnail).size(px(36.))))
                .into_any_element(),
            2 => div().child(format!("{} bytes", row_ix * 4096)).into_any_element(),
            3 => div().child(format!("2026-{:02}-{:02} 12:00", row_ix % 12 + 1, row_ix % 28 + 1)).into_any_element(),
            _ => div().child(format!("folder-{}/file-{row_ix}.jpg", row_ix % 97)).into_any_element(),
        }
    }
}

struct SpikeView {
    table: Entity<TableState<SpikeDelegate>>,
    next_row: usize,
    frames: usize,
    last_frame_at: Option<Instant>,
    frame_times: Vec<Duration>,
}

impl SpikeView {
    fn new(thumbnails: Vec<Arc<RenderImage>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let delegate = SpikeDelegate { rows: ROWS, thumbnails };
        let table = cx.new(|cx| TableState::new(delegate, window, cx));
        let view = Self {
            table,
            next_row: 0,
            frames: 0,
            last_frame_at: None,
            frame_times: Vec::new(),
        };
        Self::schedule_tick(window, cx);
        view
    }

    fn schedule_tick(window: &Window, cx: &Context<Self>) {
        let view = cx.entity();
        window.on_next_frame(move |window, cx| view.update(cx, |view, cx| view.tick(window, cx)));
    }

    fn tick(&mut self, window: &Window, cx: &mut Context<Self>) {
        if let Some(last) = self.last_frame_at
            && self.frames > WARM_UP_FRAMES
        {
            self.frame_times.push(last.elapsed());
        }
        self.last_frame_at = Some(Instant::now());
        self.frames += 1;

        if self.next_row >= ROWS {
            self.report(cx);
            return;
        }

        self.table.update(cx, |table, cx| table.scroll_to_row(self.next_row, cx));
        self.next_row += ROW_STEP;
        Self::schedule_tick(window, cx);
    }

    #[expect(clippy::print_stdout, reason = "the benchmark reports its measurement on stdout")]
    fn report(&self, cx: &Context<Self>) {
        let mut sorted = self.frame_times.clone();
        sorted.sort_unstable();
        let total: Duration = self.frame_times.iter().sum();
        let count = self.frame_times.len();
        let Some(last) = sorted.last().copied() else {
            println!("SPIKE_TABLE frames=0 no frames were measured");
            cx.quit();
            return;
        };
        let at = |quantile: usize| sorted.get((count - 1).min(count * quantile / 100)).copied().unwrap_or_default();
        println!(
            "SPIKE_TABLE frames={count} avg_ms={:.2} p95_ms={:.2} max_ms={:.2}",
            total.as_secs_f64() * 1000.0 / count as f64,
            at(95).as_secs_f64() * 1000.0,
            last.as_secs_f64() * 1000.0
        );
        cx.quit();
    }
}

impl Render for SpikeView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(DataTable::new(&self.table).stripe(false).with_size(Size::Large))
    }
}

fn make_thumbnails() -> Vec<Arc<RenderImage>> {
    (0..THUMBNAILS)
        .map(|index| {
            let image = RgbaImage::from_fn(96, 96, |x, y| {
                let tint = (index * 4) as u8;
                image::Rgba([(x * 255 / 95) as u8, (y * 255 / 95) as u8, tint, 255])
            });
            Arc::new(RenderImage::new([Frame::new(image)]))
        })
        .collect()
}

fn main() {
    application().with_assets(gpui_kit::assets::Assets).run(|cx| {
        gpui_kit::init(cx);
        let thumbnails = cx.background_executor().spawn(async { make_thumbnails() });
        cx.spawn(async move |cx| {
            let thumbnails = thumbnails.await;
            cx.update(|cx| open_window(WindowOptions::default(), cx, |window, cx| cx.new(|cx| SpikeView::new(thumbnails, window, cx))))
                .expect("The benchmark window could not be opened, so there is nothing to measure");
        })
        .detach();
    });
}
