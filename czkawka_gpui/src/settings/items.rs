//! Combo box items, the base settings of the window and the saved state of the custom select dialog.

use super::model::{
    default_manual_application_scale, default_preset_names, default_use_manual_application_scale, default_window_height, default_window_width, detect_language, ttrue,
};

use czkawka_core::common::model::{CheckingMethod, HashType};
use czkawka_core::re_exported::HashAlg;
use czkawka_core::tools::big_file::SearchMode;
use czkawka_core::tools::similar_images::GeometricInvariance;
use czkawka_core::tools::video_optimizer::{NoiseReductionMethod, VideoCodec, VideoCroppingMechanism, VideoOptimizerMode};
use image::imageops::FilterType;
use serde::{Deserialize, Serialize};

use crate::settings::combo_box::StringComboBoxItem;

pub struct ComboBoxItems {
    pub language: StringComboBoxItem<String>,
    pub hash_size: StringComboBoxItem<u8>,
    pub resize_algorithm: StringComboBoxItem<FilterType>,
    pub image_hash_alg: StringComboBoxItem<HashAlg>,
    pub image_geometric_invariance: StringComboBoxItem<GeometricInvariance>,
    pub duplicates_hash_type: StringComboBoxItem<HashType>,
    pub biggest_files_method: StringComboBoxItem<SearchMode>,
    pub audio_check_type: StringComboBoxItem<CheckingMethod>,
    pub duplicates_check_method: StringComboBoxItem<CheckingMethod>,
    pub video_optimizer_crop_type: StringComboBoxItem<VideoCroppingMechanism>,
    pub video_optimizer_mode: StringComboBoxItem<VideoOptimizerMode>,
    pub video_optimizer_video_codec: StringComboBoxItem<VideoCodec>,
    pub video_optimizer_noise_reduction: StringComboBoxItem<NoiseReductionMethod>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BasicSettings {
    #[serde(default)]
    pub default_preset: i32,
    #[serde(default = "default_preset_names")]
    pub preset_names: Vec<String>,
    #[serde(default = "default_window_width")]
    pub window_width: u32,
    #[serde(default = "default_window_height")]
    pub window_height: u32,
    #[serde(default = "detect_language")]
    pub language: String,
    #[serde(default = "ttrue")]
    pub dark_theme: bool,
    #[serde(default)]
    pub show_only_icons: bool,
    #[serde(default)]
    pub hidden_tools: Vec<String>,
    #[serde(default = "ttrue")]
    pub settings_load_windows_size_at_startup: bool,
    #[serde(default = "ttrue")]
    pub settings_load_tabs_sizes_at_startup: bool,
    #[serde(default = "default_manual_application_scale")]
    pub manual_application_scale: f32,
    #[serde(default = "default_use_manual_application_scale")]
    pub use_manual_application_scale: bool,
    #[serde(default = "ttrue")]
    pub play_audio_on_scan_completion: bool,
    #[serde(default)]
    pub show_notification_on_scan_completion: bool,

    // Select popup visibility - global (not per-preset)
    #[serde(default)]
    pub select_show_oldest: bool,
    #[serde(default)]
    pub select_show_newest: bool,
    #[serde(default)]
    pub select_show_smallest_size: bool,
    #[serde(default)]
    pub select_show_biggest_size: bool,
    #[serde(default)]
    pub select_show_smallest_resolution: bool,
    #[serde(default)]
    pub select_show_biggest_resolution: bool,
    #[serde(default)]
    pub select_show_shortest_path: bool,
    #[serde(default)]
    pub select_show_longest_path: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_oldest: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_newest: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_smallest_size: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_biggest_size: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_smallest_resolution: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_biggest_resolution: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_shortest_path: bool,
    #[serde(default = "ttrue")]
    pub select_show_except_longest_path: bool,
}

impl Default for BasicSettings {
    fn default() -> Self {
        serde_json::from_str("{}").expect("Cannot fail creating {} from string")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SavedCustomSelectColumnState {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub filter_value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedCustomSelectTabState {
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default = "ttrue")]
    pub leave_one_in_group: bool,
    #[serde(default)]
    pub columns: Vec<SavedCustomSelectColumnState>,
}

impl Default for SavedCustomSelectTabState {
    fn default() -> Self {
        Self {
            case_sensitive: false,
            leave_one_in_group: true,
            columns: Vec::new(),
        }
    }
}
