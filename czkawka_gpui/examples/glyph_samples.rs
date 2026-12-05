// Spike for milestone 0: one line of sample text per script, rendered with the
// application theme, to check that no script shows missing-glyph boxes.
// Run under a virtual display and capture the screen; the example exits by
// itself after the given number of seconds.
// Run: cargo run -p czkawka_gpui --example glyph_samples -- 8

use std::time::Duration;

use gpui_kit::component::label::Label;
use gpui_kit::{AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, WindowOptions, application, div, open_window, px};

const SAMPLES: &[(&str, &str)] = &[
    ("en", "Duplicate files take up 1.4 GB in 312 groups"),
    ("ar", "الملفات المكررة تشغل 1.4 غيغابايت في 312 مجموعة"),
    ("zh-CN", "重复文件占用 1.4 GB，分为 312 组"),
    ("ja", "重複ファイルは 312 グループで 1.4 GB を占めています"),
    ("ko", "중복 파일이 312개 그룹으로 1.4 GB를 차지합니다"),
    ("vi", "Các tệp trùng lặp chiếm 1,4 GB trong 312 nhóm"),
    ("hi", "डुप्लिकेट फ़ाइलें 312 समूहों में 1.4 GB लेती हैं"),
    ("ru", "Дубликаты занимают 1,4 ГБ в 312 группах"),
    ("el", "Τα διπλότυπα καταλαμβάνουν 1,4 GB σε 312 ομάδες"),
    ("tr", "Yinelenen dosyalar 312 grupta 1,4 GB kaplıyor"),
];

struct Samples;

impl Render for Samples {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().flex_col().gap(px(10.)).p(px(24.)).text_size(px(16.)).children(
            SAMPLES
                .iter()
                .map(|(language, text)| div().flex().gap(px(16.)).child(Label::new(format!("[{language}]"))).child(Label::new(*text))),
        )
    }
}

fn main() {
    let seconds: u64 = std::env::args().nth(1).and_then(|argument| argument.parse().ok()).unwrap_or(8);
    application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
        czkawka_gpui::fonts::install(cx);
        gpui_kit::init(cx);
        czkawka_gpui::theme::install(cx);
        open_window(WindowOptions::default(), cx, |window, cx| {
            window.set_rem_size(px(czkawka_gpui::theme::REM_SIZE));
            cx.new(|_| Samples)
        })
        .expect("The sample window could not be opened, so there is nothing to check");
        cx.spawn(async move |cx| {
            cx.background_executor().timer(Duration::from_secs(seconds)).await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
