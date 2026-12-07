//! Fluent translations.
//!
//! The crate ships the same translation files as Krokiet, one `czkawka_gpui.ftl` per language, so both
//! frontends share one set of keys and the Crowdin workflow. English is the fallback language.

use czkawka_core::localizer_core;
use i18n_embed::fluent::{FluentLanguageLoader, fluent_language_loader};
use i18n_embed::{DefaultLocalizer, DesktopLanguageRequester, LanguageLoader, Localizer};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "i18n/"]
struct Localizations;

pub static LANGUAGE_LOADER: std::sync::LazyLock<FluentLanguageLoader> = std::sync::LazyLock::new(|| {
    let loader: FluentLanguageLoader = fluent_language_loader!();

    loader
        .load_fallback_language(&Localizations)
        .expect("The English translations are missing, so no text could be shown");

    loader
});

/// Looks up a translated string. Same usage as Krokiet's `flk!`: `flk!("key")` or `flk!("key", name = value)`.
#[macro_export]
macro_rules! flk {
    ( $($tt:tt)* ) => {{
        i18n_embed_fl::fl!($crate::i18n::LANGUAGE_LOADER, $($tt)*)
    }};
}

/// The localizer that switches the language of this crate's strings.
#[must_use]
pub fn localizer() -> Box<dyn Localizer> {
    Box::from(DefaultLocalizer::new(&*LANGUAGE_LOADER, &Localizations))
}

/// Index into `LANGUAGE_LIST` of the language the system asks for, or `0` (English).
pub fn find_the_closest_language_idx_to_system() -> usize {
    let requested_languages = DesktopLanguageRequester::requested_languages();
    if let Some(language) = requested_languages.first() {
        let tag = language.to_string();
        log::info!("System language: {tag}");
        return localizer_core::find_language_idx(&tag);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: [&str; 24] = [
        "main_window_title",
        "scan_button",
        "stop_button",
        "select_button",
        "settings_dark_theme",
        "settings_section_general",
        "settings_language",
        "settings_current_preset",
        "settings_save",
        "settings_load",
        "settings_reset",
        "settings_general_settings",
        "settings_use_cache",
        "settings_recursive_search",
        "settings_thread_number",
        "settings_restart_required",
        "rust_found_empty_folders",
        "rust_found_similar_images",
        "rust_found_duplicate_files",
        "rust_found_big_files",
        "rust_no_included_paths",
        "rust_saved_preset",
        "rust_delete_confirmation",
        "rust_delete_summary",
    ];

    #[test]
    fn keys_used_by_the_shell_resolve_to_text() {
        for key in KEYS {
            let text = LANGUAGE_LOADER.get(key);
            assert!(!text.is_empty(), "key {key} resolves to an empty string");
            assert!(!text.contains(key), "key {key} is missing and echoed back");
        }
    }

    #[test]
    fn the_macro_resolves_a_key() {
        let text = flk!("scan_button");
        assert!(!text.is_empty() && text != "scan_button");
    }

    #[test]
    fn the_english_file_defines_the_tested_keys() {
        let english = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/i18n/en/czkawka_gpui.ftl")).unwrap_or_default();
        for key in KEYS {
            assert!(english.contains(&format!("{key} =")), "key {key} is not in i18n/en/czkawka_gpui.ftl");
        }
    }

    #[test]
    fn the_system_language_index_points_into_the_language_list() {
        let index = find_the_closest_language_idx_to_system();
        assert!(localizer_core::LANGUAGE_LIST.get(index).is_some());
    }
}
