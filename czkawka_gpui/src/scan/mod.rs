//! Running the core tools on a worker thread and bringing the result back to the UI.
//!
//! A scan never touches the UI. It gets a `ScanData`, runs the tool, and sends one `ScanOutcome`
//! over a channel; the UI drains that channel on its own thread.

pub mod duplicate;
pub mod extra_tools;
pub mod list_tools;
pub mod media_tools;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_extra;
#[cfg(test)]
mod tests_list;
#[cfg(test)]
mod tests_media;
/// Sample data for tests of other modules.
#[cfg(test)]
pub mod tests_support;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};

use crossbeam_channel::{Receiver, Sender};
use czkawka_core::common::progress_data::ProgressData;
use czkawka_core::common::tool_data::CommonData;
use czkawka_core::helpers::messages::MessageLimit;

use crate::rows::PlainRow;
use crate::settings::combo_box::StringComboBoxItem;
use crate::settings::model::SettingsCustom;
use crate::shared_models::SharedModels;
use crate::tabs::ActiveTab;

/// Everything a worker thread needs to run one scan.
/// Where a running scan reports: its progress and, once, its outcome.
#[derive(Clone)]
pub struct ScanHandle {
    pub tab: ActiveTab,
    pub outcome: Receiver<ScanOutcome>,
    pub progress: Arc<Receiver<ProgressData>>,
}

/// Whether the tab's scan is ported and can be started.
#[must_use]
pub fn supports(tab: ActiveTab) -> bool {
    table_tabs::LIST_TOOLS.contains(&tab)
}

/// Every tab with a ported scan.
mod table_tabs {
    use crate::tabs::ActiveTab;

    pub const LIST_TOOLS: [ActiveTab; 15] = [
        ActiveTab::DuplicateFiles,
        ActiveTab::EmptyFolders,
        ActiveTab::EmptyFiles,
        ActiveTab::BigFiles,
        ActiveTab::TemporaryFiles,
        ActiveTab::InvalidSymlinks,
        ActiveTab::BrokenFiles,
        ActiveTab::BadExtensions,
        ActiveTab::BadNames,
        ActiveTab::SimilarImages,
        ActiveTab::SimilarVideos,
        ActiveTab::SimilarMusic,
        ActiveTab::ExifRemover,
        ActiveTab::VideoOptimizer,
        ActiveTab::DiskUsage,
    ];
}

/// Runs the scan of the tab on a worker thread. `None` for a tab without a ported scan.
pub fn spawn(tab: ActiveTab, data: ScanData) -> Option<ScanHandle> {
    let progress = Arc::new(data.progress_receiver.clone());
    let outcome = match tab {
        ActiveTab::DuplicateFiles => duplicate::spawn(data),
        ActiveTab::EmptyFolders => list_tools::spawn_empty_folders(data),
        ActiveTab::EmptyFiles => list_tools::spawn_empty_files(data),
        ActiveTab::BigFiles => list_tools::spawn_big_files(data),
        ActiveTab::TemporaryFiles => list_tools::spawn_temporary_files(data),
        ActiveTab::InvalidSymlinks => list_tools::spawn_invalid_symlinks(data),
        ActiveTab::BrokenFiles => list_tools::spawn_broken_files(data),
        ActiveTab::BadExtensions => list_tools::spawn_bad_extensions(data),
        ActiveTab::BadNames => list_tools::spawn_bad_names(data),
        ActiveTab::SimilarImages => media_tools::spawn_similar_images(data),
        ActiveTab::SimilarVideos => media_tools::spawn_similar_videos(data),
        ActiveTab::SimilarMusic => media_tools::spawn_same_music(data),
        ActiveTab::ExifRemover => extra_tools::spawn_exif_remover(data),
        ActiveTab::VideoOptimizer => extra_tools::spawn_video_optimizer(data),
        ActiveTab::DiskUsage => crate::disk_usage::scan::spawn(data),
        _ => return None,
    };
    Some(ScanHandle { tab, outcome, progress })
}

/// Runs a tool on a worker thread and returns where its outcome will arrive.
macro_rules! spawn_tool {
    ($spawn:ident, $run:path) => {
        pub fn $spawn(sd: ScanData) -> crossbeam_channel::Receiver<ScanOutcome> {
            let (sender, receiver) = crossbeam_channel::bounded(1);
            std::thread::Builder::new()
                .stack_size(czkawka_core::common::consts::DEFAULT_THREAD_SIZE)
                .spawn(move || {
                    let _ = sender.send($run(&sd));
                })
                .expect("A scan thread could not be started, so nothing can be searched");
            receiver
        }
    };
}
pub(crate) use spawn_tool;

pub struct ScanData {
    pub progress_sender: Sender<ProgressData>,
    /// The other end of the progress channel. The core sends progress from its own thread, so this
    /// receiver must stay alive as long as the scan; keep it next to the sender.
    pub progress_receiver: Receiver<ProgressData>,
    pub stop_flag: Arc<AtomicBool>,
    pub custom_settings: SettingsCustom,
    pub shared_models: Arc<StdMutex<SharedModels>>,
}

/// What a finished scan hands back to the UI.
#[derive(Debug)]
pub struct ScanOutcome {
    pub tab: ActiveTab,
    pub rows: Vec<PlainRow>,
    /// Set when the tool refused to run; shown as an error.
    pub critical: Option<String>,
    /// Warnings and notes collected by the tool.
    pub messages: String,
    /// One sentence with the result, already translated.
    pub summary: String,
    /// Whether the scan was stopped before it finished.
    pub stopped: bool,
    pub items_found: usize,
    pub groups: usize,
    /// The chart of the disk usage tool, which lists no rows.
    pub chart: Option<Box<crate::disk_usage::chart::Chart>>,
}

/// Copies the search settings into a tool and clears its stop flag.
pub fn set_common_settings<T>(component: &mut T, custom_settings: &SettingsCustom, stop_flag: &Arc<AtomicBool>)
where
    T: CommonData,
{
    stop_flag.store(false, Ordering::Relaxed);

    component.set_included_paths(custom_settings.included_paths.clone());
    component.set_reference_paths(custom_settings.included_paths_referenced.clone());
    component.set_excluded_paths(custom_settings.excluded_paths.clone());
    component.set_recursive_search(custom_settings.recursive_search);
    component.set_minimal_file_size(custom_settings.minimum_file_size as u64 * 1024);
    component.set_maximal_file_size(custom_settings.maximum_file_size as u64 * 1024);
    component.set_allowed_extensions(custom_settings.allowed_extensions.split(',').map(str::to_string).collect());
    component.set_excluded_extensions(custom_settings.excluded_extensions.split(',').map(str::to_string).collect());
    component.set_excluded_items(custom_settings.excluded_items.split(',').map(str::to_string).collect());
    component.set_exclude_other_filesystems(custom_settings.ignore_other_file_systems);
    component.set_use_cache(custom_settings.use_cache);
    component.set_save_also_as_json(custom_settings.save_also_as_json);
    component.set_delete_outdated_cache(custom_settings.delete_outdated_cache_entries);
    component.set_hide_hard_links(custom_settings.hide_hard_links);
}

/// The critical message, if any, and the other messages of a tool.
pub fn text_messages_of<T>(component: &T) -> (Option<String>, String)
where
    T: CommonData,
{
    let text_messages = component.get_text_messages();
    (text_messages.critical.clone(), text_messages.create_messages_text(MessageLimit::NoLimit))
}

/// The value stored in the settings under a config name, or the first item when the name is unknown.
pub fn combo_value<T>(config_name: &str, items: &[StringComboBoxItem<T>]) -> T
where
    T: Clone + std::fmt::Debug,
{
    items
        .iter()
        .find(|item| item.config_name == config_name)
        .or_else(|| items.first())
        .map(|item| item.value.clone())
        .expect("A combo box without items cannot describe a setting")
}
