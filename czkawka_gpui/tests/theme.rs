//! Headless checks of the theme tokens.
//! Run with `cargo test -p czkawka_gpui`.

use czkawka_gpui::{fonts, theme};
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{TestAppContext, px};

#[gpui_kit::gpui::test]
fn inter_survives_theme_switch(cx: &TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        fonts::install(cx);
        theme::install(cx);

        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            Theme::change(mode, None, cx);
            let current = Theme::global(cx);
            assert_eq!(current.font_family, fonts::FONT_FAMILY, "font family after switching to {mode:?}");
            assert_eq!(current.font_size, px(theme::FONT_SIZE));
            assert_eq!(current.radius, px(theme::RADIUS as f32));
            assert_eq!(current.radius_lg, px(theme::RADIUS_LARGE as f32));
        }
    });
}

#[gpui_kit::gpui::test]
fn switching_modes_swaps_the_token_colors(cx: &TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);

        let expected = |mode: ThemeMode| theme::hex("background", mode);
        Theme::change(ThemeMode::Light, None, cx);
        let light = Theme::global(cx).background;
        Theme::change(ThemeMode::Dark, None, cx);
        let dark = Theme::global(cx).background;

        assert_eq!(expected(ThemeMode::Light).as_ref(), "#F2F4F7");
        assert_eq!(expected(ThemeMode::Dark).as_ref(), "#1C1C1C");
        assert_ne!(light, dark);
    });
}

#[test]
fn token_names_are_unique() {
    let mut names: Vec<&str> = theme::TOKENS.iter().map(|token| token.name).collect();
    let total = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), total);
    assert_eq!(total, 17, "the specification lists 17 color tokens");
}

#[test]
fn tokens_fit_the_specification_values() {
    let find = |name: &str| theme::TOKENS.iter().find(|token| token.name == name).copied();
    assert_eq!(
        find("primary"),
        Some(theme::Token {
            name: "primary",
            light: 0x2F5D9E,
            dark: 0x7FA6E0
        })
    );
    assert_eq!(
        find("danger"),
        Some(theme::Token {
            name: "danger",
            light: 0xC0392B,
            dark: 0xF0716A
        })
    );
    assert_eq!(
        find("row_selected"),
        Some(theme::Token {
            name: "row_selected",
            light: 0xC5D5E6,
            dark: 0x444444
        })
    );
    assert_eq!(
        find("scrim"),
        Some(theme::Token {
            name: "scrim",
            light: 0x808080CC,
            dark: 0x808080CC
        })
    );
}

#[test]
fn hex_values_are_valid_colors() {
    for token in theme::TOKENS {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let value = theme::hex(token.name, mode);
            assert!(value.starts_with('#') && (value.len() == 7 || value.len() == 9), "{}", value);
        }
    }
}
