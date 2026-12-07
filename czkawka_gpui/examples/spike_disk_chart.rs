// Spike for milestone 0: draws the treemap and the sunburst rasteriser output
// as GPUI images, side by side, for a small synthetic tree.
// Run: cargo run -p czkawka_gpui --example spike_disk_chart -- 8

use std::sync::Arc;
use std::time::Duration;

use czkawka_core::tools::disk_usage::category::FileCategory;
use czkawka_core::tools::disk_usage::layout::{Layout, LayoutKind, LayoutOptions};
use czkawka_core::tools::disk_usage::tree::{DiskNode, DiskTree};
use czkawka_gpui::disk_usage::{ChartGeometry, RenderSettings, render_chart};
use gpui_kit::component::label::Label;
use gpui_kit::{AppContext as _, Context, IntoElement, ParentElement as _, Render, RenderImage, Styled as _, Window, WindowOptions, application, div, img, open_window, px};

const SIDE: u32 = 360;

fn tree() -> DiskNode {
    let media = DiskNode::directory(
        "media",
        vec![
            DiskNode::file("song.mp3", 300, FileCategory::Audio),
            DiskNode::file("photo.jpg", 120, FileCategory::Image),
            DiskNode::file("clip.mp4", 900, FileCategory::Video),
        ],
    );
    let code = DiskNode::directory("code", vec![DiskNode::file("program.bin", 100, FileCategory::Binary)]);
    let docs = DiskNode::directory("docs", vec![DiskNode::file("notes.txt", 40, FileCategory::Document)]);
    let archive = DiskNode::directory("backup", vec![DiskNode::file("old.zip", 500, FileCategory::Archive)]);
    DiskNode::directory("/root", vec![media, code, docs, archive, DiskNode::file("other.dat", 60, FileCategory::Other)])
}

fn chart(kind: LayoutKind) -> Option<Arc<RenderImage>> {
    let options = LayoutOptions {
        min_size_fraction: 0.0,
        ..LayoutOptions::new(kind)
    };
    let layout = Layout::build(&DiskTree::new(vec![tree()]), &options);
    let settings = RenderSettings {
        geometry: ChartGeometry { width: SIDE, height: SIDE, kind },
        levels: 4,
        dark_theme: false,
        nested_borders: true,
        highlight: None,
    };
    render_chart(&layout, &settings, &|| true).map(|image| Arc::new(RenderImage::new([image::Frame::new(image)])))
}

struct Charts {
    treemap: Option<Arc<RenderImage>>,
    sunburst: Option<Arc<RenderImage>>,
}

impl Render for Charts {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let panel = |title: &'static str, image: Option<Arc<RenderImage>>| {
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(Label::new(title))
                .child(div().size(px(SIDE as f32)).children(image.map(|image| img(image).size_full())))
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(32.))
            .child(panel("Treemap", self.treemap.clone()))
            .child(panel("Sunburst", self.sunburst.clone()))
    }
}

fn main() {
    let seconds: u64 = std::env::args().nth(1).and_then(|argument| argument.parse().ok()).unwrap_or(8);
    let treemap = chart(LayoutKind::Treemap);
    let sunburst = chart(LayoutKind::Sunburst);
    application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
        czkawka_gpui::fonts::install(cx);
        gpui_kit::init(cx);
        czkawka_gpui::theme::install(cx);
        open_window(WindowOptions::default(), cx, |window, cx| {
            window.set_rem_size(px(czkawka_gpui::theme::REM_SIZE));
            cx.new(|_| Charts { treemap, sunburst })
        })
        .expect("The chart window could not be opened, so there is nothing to check");
        cx.spawn(async move |cx| {
            cx.background_executor().timer(Duration::from_secs(seconds)).await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
