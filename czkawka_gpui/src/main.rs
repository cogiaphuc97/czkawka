// czkawka_gpui - desktop frontend of czkawka_core built on GPUI Kit.
// Docs: czkawka_gpui/AGENTS.md

use gpui_kit::component::{Theme, label::Label};
use gpui_kit::{AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, WindowOptions, application, div, open_window, px};

struct Shell;

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().items_center().justify_center().child(Label::new("czkawka_gpui"))
    }
}

fn main() {
    application().with_assets(gpui_kit::assets::Assets).run(|cx| {
        czkawka_gpui::fonts::install(cx);
        gpui_kit::init(cx);
        czkawka_gpui::theme::install(cx);
        open_window(WindowOptions::default(), cx, |window, cx| {
            window.set_rem_size(px(czkawka_gpui::theme::REM_SIZE));
            Theme::sync_system_appearance(Some(window), cx);
            cx.new(|_| Shell)
        })
        .expect("The main window could not be opened, so there is nothing to show");
    });
}
