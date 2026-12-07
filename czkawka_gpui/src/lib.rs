// czkawka_gpui - desktop frontend of czkawka_core built on GPUI Kit.
// Docs: czkawka_gpui/AGENTS.md

#[cfg(feature = "audio")]
pub mod audio;
pub mod columns;
pub mod common;
pub mod compare;
pub mod dialogs;
pub mod disk_usage;
pub mod file_actions;
pub mod fonts;
pub mod i18n;
pub mod rows;
pub mod scan;
pub mod settings;
pub mod shared_models;
pub mod shell;
pub mod sort;
pub mod tabs;
pub mod theme;

/// A variable of a headless screenshot run, like `CZKAWKA_GPUI_TAB`. Such runs only exist for
/// debug builds, so a release build ignores every `CZKAWKA_GPUI_*` variable.
pub fn screenshot_var(name: &str) -> Option<std::ffi::OsString> {
    cfg!(debug_assertions).then(|| std::env::var_os(name)).flatten()
}

/// Same as [`screenshot_var`], for a variable that is read as text.
pub fn screenshot_value(name: &str) -> Result<String, std::env::VarError> {
    if cfg!(debug_assertions) {
        std::env::var(name)
    } else {
        Err(std::env::VarError::NotPresent)
    }
}
