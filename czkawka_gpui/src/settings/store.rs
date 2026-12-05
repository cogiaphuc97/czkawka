//! Reading and writing the settings files. The paths and the format are the ones Krokiet uses,
//! so both frontends share one configuration.

use std::path::PathBuf;

use czkawka_core::common::config_cache_path::get_config_cache_path;
use serde::{Deserialize, Serialize};

use super::consts::PRESET_NUMBER;
use super::items::BasicSettings;
use super::model::SettingsCustom;

/// Creates the base settings file and one file per preset when they are missing.
pub fn create_default_settings_files() {
    let base_config_file = get_base_config_file();
    if let Some(base_config_file) = base_config_file
        && !base_config_file.is_file()
    {
        log_on_error(save_data_to_file(Some(base_config_file), &BasicSettings::default()));
    }

    for preset in 0..PRESET_NUMBER {
        let config_file = get_config_file(preset as i32);
        if let Some(config_file) = config_file
            && !config_file.is_file()
        {
            log_on_error(save_data_to_file(Some(config_file), &SettingsCustom::default()));
        }
    }
}

/// Loads the base settings, or the defaults when the file is missing or broken.
#[must_use]
pub fn load_base_settings() -> BasicSettings {
    load_data_from_file(get_base_config_file()).unwrap_or_default()
}

/// Loads one preset, or the defaults when the file is missing or broken.
#[must_use]
pub fn load_preset(number: i32) -> SettingsCustom {
    load_data_from_file(get_config_file(number)).unwrap_or_default()
}

/// Saves one preset; the error says what went wrong when it did.
pub fn save_preset(number: i32, settings: &SettingsCustom) -> Result<(), String> {
    save_data_to_file(get_config_file(number), settings)
}

/// Reads a JSON file into `T`.
pub fn load_data_from_file<T>(config_file: Option<PathBuf>) -> Result<T, String>
where
    for<'de> T: Deserialize<'de>,
{
    let Some(config_file) = config_file else {
        return Err("Cannot get config file".into());
    };
    if !config_file.is_file() {
        return Err(format!("Config file \"{}\" doesn't exist", config_file.to_string_lossy()));
    }

    let serialized = std::fs::read_to_string(&config_file).map_err(|error| format!("Cannot read config file: {error}"))?;
    serde_json::from_str(&serialized).map_err(|error| format!("Cannot deserialize settings from \"{}\": {error}", config_file.to_string_lossy()))
}

/// Writes `T` as pretty JSON, creating the folder when needed.
pub fn save_data_to_file<T>(config_file: Option<PathBuf>, serializable_data: &T) -> Result<(), String>
where
    T: Serialize,
{
    let Some(config_file) = config_file else {
        return Err("Cannot get config file".into());
    };
    if let Some(parent) = config_file.parent()
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        return Err(format!("Cannot create config folder \"{}\": {error}", parent.to_string_lossy()));
    }

    let serialized = serde_json::to_string_pretty(serializable_data).map_err(|error| format!("Cannot serialize settings: {error}"))?;
    std::fs::write(&config_file, serialized).map_err(|error| format!("Cannot save config file \"{}\": {error}", config_file.to_string_lossy()))
}

/// `config_general.json` in the configuration folder.
#[must_use]
pub fn get_base_config_file() -> Option<PathBuf> {
    get_config_cache_path().map(|path| path.config_folder.join("config_general.json"))
}

/// `config_preset_<number>.json` in the configuration folder.
#[must_use]
pub fn get_config_file(number: i32) -> Option<PathBuf> {
    get_config_cache_path().map(|path| path.config_folder.join(preset_file_name(number)))
}

/// The file name of one preset, the same as Krokiet's.
#[must_use]
pub fn preset_file_name(number: i32) -> String {
    format!("config_preset_{number}.json")
}

fn log_on_error(result: Result<(), String>) {
    if let Err(error) = result {
        log::error!("Cannot create a default settings file: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("czkawka_gpui_settings_test_{}_{}.json", name, std::process::id()))
    }

    fn cleanup(path: &PathBuf) {
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn custom_settings_round_trip_through_a_file() {
        let path = temp_file("custom");
        cleanup(&path);
        let original = SettingsCustom {
            excluded_items: "*.tmp\n*.bak".into(),
            included_paths: vec![PathBuf::from("/home/user/Documents")],
            ..SettingsCustom::default()
        };

        save_data_to_file(Some(path.clone()), &original).unwrap();
        let loaded: SettingsCustom = load_data_from_file(Some(path.clone())).unwrap();

        let as_json = |value: &SettingsCustom| serde_json::to_string(value).unwrap();
        assert_eq!(as_json(&loaded), as_json(&original));
        cleanup(&path);
    }

    #[test]
    fn the_settings_of_every_list_tool_survive_a_round_trip() {
        let path = temp_file("list-tools");
        cleanup(&path);
        let original = SettingsCustom {
            biggest_files_sub_method: "smallest".into(),
            biggest_files_sub_number_of_files: 7,
            empty_files_sub_zero_byte_content: true,
            empty_files_sub_non_printable_content: true,
            broken_files_sub_pdf: false,
            broken_files_sub_audio: false,
            broken_files_sub_image: false,
            broken_files_sub_archive: false,
            broken_files_sub_video_ffprobe: true,
            broken_files_sub_video_ffmpeg: true,
            broken_files_sub_font: false,
            broken_files_sub_markup: false,
            bad_names_sub_uppercase_extension: false,
            bad_names_sub_emoji_used: true,
            bad_names_sub_space_at_start_end: true,
            bad_names_sub_non_ascii: true,
            bad_names_sub_restricted_charset_enabled: true,
            bad_names_sub_restricted_charset: vec!['a', '0'],
            bad_names_sub_remove_duplicated: true,
            ..SettingsCustom::default()
        };

        save_data_to_file(Some(path.clone()), &original).unwrap();
        let loaded: SettingsCustom = load_data_from_file(Some(path.clone())).unwrap();

        let as_json = |value: &SettingsCustom| serde_json::to_string(value).unwrap();
        assert_eq!(as_json(&loaded), as_json(&original));
        cleanup(&path);
    }

    #[test]
    fn base_settings_round_trip_through_a_file() {
        let path = temp_file("base");
        cleanup(&path);
        let original = BasicSettings {
            dark_theme: true,
            ..BasicSettings::default()
        };

        save_data_to_file(Some(path.clone()), &original).unwrap();
        let loaded: BasicSettings = load_data_from_file(Some(path.clone())).unwrap();

        let as_json = |value: &BasicSettings| serde_json::to_string(value).unwrap();
        assert_eq!(as_json(&loaded), as_json(&original));
        cleanup(&path);
    }

    #[test]
    fn a_missing_file_is_an_error_not_a_panic() {
        let path = temp_file("missing");
        cleanup(&path);
        let loaded: Result<BasicSettings, String> = load_data_from_file(Some(path));
        let Err(message) = loaded else {
            panic!("a missing file must not load");
        };
        assert!(message.contains("doesn't exist"), "{message}");
        let loaded: Result<BasicSettings, String> = load_data_from_file(None);
        assert_eq!(loaded.err(), Some("Cannot get config file".to_string()));
    }

    #[test]
    fn preset_files_use_krokiet_file_names() {
        assert_eq!(preset_file_name(3), "config_preset_3.json");
    }
}
