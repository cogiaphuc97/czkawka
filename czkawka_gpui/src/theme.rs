//! Design tokens of the application: Inter, Lucide icons and the spacing scale
//! of GPUI Kit. The values come from the design specification, sections 6.2 to 6.5.

use std::rc::Rc;

use gpui_kit::App;
use gpui_kit::SharedString;
use gpui_kit::component::{Theme, ThemeConfig, ThemeConfigColors, ThemeMode};

use crate::fonts;

/// Base text size in pixels.
pub const FONT_SIZE: f32 = 13.0;
/// Size of one rem in pixels. A medium GPUI Kit control is 2rem, so 28px.
pub const REM_SIZE: f32 = 14.0;
/// Corner radius of controls in pixels.
pub const RADIUS: usize = 4;
/// Corner radius of popups and dialogs in pixels.
pub const RADIUS_LARGE: usize = 6;

/// One color token with its light and dark value, written as `0xRRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub name: &'static str,
    pub light: u32,
    pub dark: u32,
}

/// Every color token of the specification, section 6.3.
pub const TOKENS: &[Token] = &[
    Token {
        name: "background",
        light: 0xF2F4F7,
        dark: 0x1C1C1C,
    },
    Token {
        name: "surface",
        light: 0xFFFFFF,
        dark: 0x262626,
    },
    Token {
        name: "surface_header",
        light: 0xDCE4EE,
        dark: 0x161616,
    },
    Token {
        name: "foreground",
        light: 0x1B1F24,
        dark: 0xECECEC,
    },
    Token {
        name: "muted_foreground",
        light: 0x586474,
        dark: 0x9A9A9A,
    },
    Token {
        name: "border",
        light: 0xC9D2DC,
        dark: 0x3A3A3A,
    },
    Token {
        name: "primary",
        light: 0x2F5D9E,
        dark: 0x7FA6E0,
    },
    Token {
        name: "primary_foreground",
        light: 0xFFFFFF,
        dark: 0x0E1626,
    },
    Token {
        name: "row_hover",
        light: 0xDCE5EF,
        dark: 0x333333,
    },
    Token {
        name: "row_selected",
        light: 0xC5D5E6,
        dark: 0x444444,
    },
    Token {
        name: "row_selected_hover",
        light: 0xB5C8DC,
        dark: 0x555555,
    },
    Token {
        name: "danger",
        light: 0xC0392B,
        dark: 0xF0716A,
    },
    Token {
        name: "warning",
        light: 0x9A6200,
        dark: 0xE0A030,
    },
    Token {
        name: "success",
        light: 0x1F8A4C,
        dark: 0x4CC38A,
    },
    Token {
        name: "compare_left",
        light: 0x224488,
        dark: 0x6699CC,
    },
    Token {
        name: "compare_right",
        light: 0x885522,
        dark: 0xCC9966,
    },
    Token {
        name: "scrim",
        light: 0x808080CC,
        dark: 0x808080CC,
    },
];

/// Returns a token as a CSS color for one mode.
///
/// An unknown name is a programming error. It renders magenta so it is visible,
/// and the `every_mapped_token_name_exists` test fails on it.
#[must_use]
pub fn hex(name: &str, mode: ThemeMode) -> SharedString {
    let Some(token) = TOKENS.iter().find(|token| token.name == name) else {
        debug_assert!(false, "unknown color token `{name}`");
        return "#FF00FF".into();
    };
    let value = if mode.is_dark() { token.dark } else { token.light };
    if value > 0xFF_FFFF {
        format!("#{value:08X}").into()
    } else {
        format!("#{value:06X}").into()
    }
}

fn colors(mode: ThemeMode) -> ThemeConfigColors {
    let mut colors = ThemeConfigColors::default();
    let set = |field: &mut Option<SharedString>, name: &str| *field = Some(hex(name, mode));

    set(&mut colors.background, "background");
    set(&mut colors.foreground, "foreground");
    set(&mut colors.popover, "surface");
    set(&mut colors.popover_foreground, "foreground");
    set(&mut colors.input, "surface");
    set(&mut colors.muted, "surface");
    set(&mut colors.muted_foreground, "muted_foreground");
    set(&mut colors.border, "border");
    set(&mut colors.window_border, "border");
    set(&mut colors.sidebar_border, "border");
    set(&mut colors.title_bar_border, "border");
    set(&mut colors.status_bar_border, "border");
    set(&mut colors.table_row_border, "border");
    set(&mut colors.primary, "primary");
    set(&mut colors.primary_hover, "primary");
    set(&mut colors.primary_active, "primary");
    set(&mut colors.primary_foreground, "primary_foreground");
    set(&mut colors.button_primary, "primary");
    set(&mut colors.button_primary_hover, "primary");
    set(&mut colors.button_primary_active, "primary");
    set(&mut colors.button_primary_foreground, "primary_foreground");
    set(&mut colors.link, "primary");
    set(&mut colors.link_hover, "primary");
    set(&mut colors.link_active, "primary");
    set(&mut colors.ring, "primary");
    set(&mut colors.accent, "row_hover");
    set(&mut colors.accent_foreground, "foreground");
    set(&mut colors.sidebar, "background");
    set(&mut colors.sidebar_foreground, "foreground");
    set(&mut colors.title_bar, "background");
    set(&mut colors.status_bar, "background");
    set(&mut colors.table, "surface");
    set(&mut colors.table_head, "surface_header");
    set(&mut colors.table_head_foreground, "foreground");
    set(&mut colors.table_hover, "row_hover");
    set(&mut colors.table_active, "row_selected");
    set(&mut colors.list, "surface");
    set(&mut colors.list_head, "surface_header");
    set(&mut colors.list_hover, "row_hover");
    set(&mut colors.list_active, "row_selected");
    set(&mut colors.selection, "row_selected");
    set(&mut colors.danger, "danger");
    set(&mut colors.danger_hover, "danger");
    set(&mut colors.button_danger, "danger");
    set(&mut colors.button_danger_hover, "danger");
    set(&mut colors.button_danger_foreground, "primary_foreground");
    set(&mut colors.warning, "warning");
    set(&mut colors.button_warning, "warning");
    set(&mut colors.success, "success");
    set(&mut colors.button_success, "success");
    set(&mut colors.info, "compare_left");
    set(&mut colors.overlay, "scrim");
    colors
}

fn config(mode: ThemeMode) -> ThemeConfig {
    let mut config = ThemeConfig::default();
    config.is_default = true;
    config.name = if mode.is_dark() { "czkawka-dark" } else { "czkawka-light" }.into();
    config.mode = mode;
    config.font_size = Some(FONT_SIZE);
    config.font_family = Some(fonts::FONT_FAMILY.into());
    config.radius = Some(RADIUS);
    config.radius_lg = Some(RADIUS_LARGE);
    config.shadow = Some(false);
    config.colors = colors(mode);
    config
}

/// Installs the light and dark token sets and activates the light one.
/// Call it after `gpui_kit::init` and after `fonts::install`.
pub fn install(cx: &mut App) {
    let theme = Theme::global_mut(cx);
    theme.light_theme = Rc::new(config(ThemeMode::Light));
    theme.dark_theme = Rc::new(config(ThemeMode::Dark));
    Theme::change(ThemeMode::Light, None, cx);
    Theme::sync_base(cx);
}
