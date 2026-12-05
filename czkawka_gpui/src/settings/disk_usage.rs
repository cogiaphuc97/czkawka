//! Settings of the disk usage tool.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiskUsageSettings {
    #[serde(default)]
    pub sunburst: bool,
    #[serde(default = "default_depth")]
    pub depth: u32,
    #[serde(default = "default_content_detection_index")]
    pub content_detection_index: i32,
    #[serde(default = "ttrue")]
    pub ignore_excluded_items: bool,
    #[serde(default)]
    pub ignore_excluded_directories: bool,
    #[serde(default)]
    pub nested_borders: bool,
    #[serde(default = "ttrue")]
    pub folder_headers: bool,
    #[serde(default = "default_group_exponent")]
    pub group_exponent: u32,
    #[serde(default = "default_min_item_px")]
    pub min_item_px: u32,
    #[serde(default)]
    pub folder_block_px: u32,
    /// Indices of the file types hidden in the chart.
    #[serde(default)]
    pub disabled_categories: Vec<usize>,
}

impl Default for DiskUsageSettings {
    fn default() -> Self {
        serde_json::from_str("{}").expect("Cannot fail creating {} from string")
    }
}

const fn ttrue() -> bool {
    true
}

const fn default_depth() -> u32 {
    6
}

const fn default_content_detection_index() -> i32 {
    1
}

const fn default_group_exponent() -> u32 {
    6
}

const fn default_min_item_px() -> u32 {
    1
}
