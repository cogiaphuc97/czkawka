// czkawka_gpui - desktop frontend of czkawka_core built on GPUI Kit.
// Docs: czkawka_gpui/AGENTS.md

use gpui_kit::component::Theme;
use gpui_kit::{AppContext as _, WindowOptions, application, open_window, px};

fn main() {
    // Logs go to stderr when RUST_LOG is set, for headless runs.
    let _ = env_logger::try_init();
    let config_cache_path_set_result = czkawka_core::common::config_cache_path::set_config_cache_path("Czkawka", "Krokiet");
    czkawka_core::common::config_cache_path::print_infos_and_warnings(config_cache_path_set_result.infos, config_cache_path_set_result.warnings);
    czkawka_core::common::image::register_image_decoding_hooks();

    application().with_assets(gpui_kit::assets::AllAssets).run(|cx| {
        czkawka_gpui::fonts::install(cx);
        gpui_kit::init(cx);
        czkawka_gpui::theme::install(cx);
        czkawka_gpui::settings::store::create_default_settings_files();
        let mut base_settings = czkawka_gpui::settings::store::load_base_settings();
        // A headless screenshot run chooses the theme with CZKAWKA_GPUI_DARK=1 or =0; without it
        // the saved setting decides.
        match czkawka_gpui::screenshot_value("CZKAWKA_GPUI_DARK").as_deref() {
            Ok("0") => base_settings.dark_theme = false,
            Ok(_) => base_settings.dark_theme = true,
            Err(_) => {}
        }
        let preset = czkawka_gpui::settings::store::load_preset(0);
        let preset = settings_for_screenshot_run(preset);
        let mut shell = czkawka_gpui::shell::Shell::new(preset);
        // A headless screenshot run names the tab to open with its title key, like
        // CZKAWKA_GPUI_TAB=tool_bad_names.
        if let Ok(key) = czkawka_gpui::screenshot_value("CZKAWKA_GPUI_TAB")
            && let Some(tab) = czkawka_gpui::tabs::ALL_TABS.iter().find(|tab| czkawka_gpui::shell::tab_title_key(**tab) == key)
        {
            shell.select_tab(*tab);
        }
        // The app draws its own title bar, so the window asks for no system bar: WSLg draws none
        // on Wayland, and then the window could not be moved.
        let window_options = WindowOptions {
            window_decorations: Some(gpui_kit::WindowDecorations::Client),
            ..window_options_from_environment().unwrap_or_else(gpui_kit::component::TitleBar::window_options)
        };
        open_window(window_options, cx, |window, cx| {
            window.set_rem_size(px(czkawka_gpui::theme::REM_SIZE));
            if base_settings.dark_theme {
                Theme::change(gpui_kit::component::ThemeMode::Dark, Some(window), cx);
            } else {
                Theme::sync_system_appearance(Some(window), cx);
            }
            cx.new(|cx| {
                czkawka_gpui::shell::view::ShellView::with_theme(
                    shell,
                    czkawka_gpui::shell::view::PollInterval(czkawka_gpui::shell::view::SCAN_POLL_INTERVAL),
                    base_settings.dark_theme,
                    window,
                    cx,
                )
            })
        })
        .expect("The main window could not be opened, so there is nothing to show");
    });
}

/// `CZKAWKA_GPUI_SCAN_PATH=<folder>` replaces the folders to scan with one folder. Used by
/// headless screenshot runs, which cannot type a path into the settings.
fn settings_for_screenshot_run(mut settings: czkawka_gpui::settings::model::SettingsCustom) -> czkawka_gpui::settings::model::SettingsCustom {
    if let Ok(path) = czkawka_gpui::screenshot_value("CZKAWKA_GPUI_SCAN_PATH")
        && !path.is_empty()
    {
        settings.included_paths = vec![std::path::PathBuf::from(path)];
    }
    settings
}

/// `CZKAWKA_GPUI_WINDOW=<width>x<height>` sets the window size; used by headless screenshot runs.
fn window_options_from_environment() -> Option<WindowOptions> {
    let value = czkawka_gpui::screenshot_value("CZKAWKA_GPUI_WINDOW").ok()?;
    let (width, height) = value.split_once('x')?;
    let size = gpui_kit::Size {
        width: px(width.parse().ok()?),
        height: px(height.parse().ok()?),
    };
    let bounds = gpui_kit::Bounds {
        origin: gpui_kit::Point { x: px(0.), y: px(0.) },
        size,
    };
    Some(WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(bounds)),
        ..gpui_kit::component::TitleBar::window_options()
    })
}
