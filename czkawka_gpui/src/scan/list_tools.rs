//! The eight tools that list files without groups: empty folders, empty files, big files,
//! temporary files, invalid symlinks, broken files, bad extensions and bad names.
//!
//! Each one builds its core tool from the settings, runs it, and turns what it found into rows.
//! The rows follow the string columns of `crate::common` for the tool's tab.

use std::path::Path;

use czkawka_core::common::formatting::format_time;
use czkawka_core::common::model::FileEntry;
use czkawka_core::common::path_utils::split_path;
use czkawka_core::common::tool_data::CommonData as _;
use czkawka_core::common::traits::Search as _;
use czkawka_core::tools::bad_extensions::{BadExtensions, BadExtensionsParameters, BadFileEntry};
use czkawka_core::tools::bad_names::{BadNameEntry, BadNames, BadNamesParameters, NameIssues};
use czkawka_core::tools::big_file::{BigFile, BigFileParameters};
use czkawka_core::tools::broken_files::{BrokenEntry, BrokenFiles, BrokenFilesParameters, CheckedTypes};
use czkawka_core::tools::empty_files::{EmptyFiles, EmptyFilesParameters};
use czkawka_core::tools::empty_folder::{EmptyFolder, FolderEntry};
use czkawka_core::tools::invalid_symlinks::{InvalidSymlinks, SymlinksFileEntry};
use czkawka_core::tools::temporary::{Temporary, TemporaryFileEntry, TemporaryParameters};
use humansize::{BINARY, format_size};

use crate::common::split_u64_into_i32s;
use crate::flk;
use crate::rows::{RowContent, flat_rows};
use crate::scan::duplicate::get_dt_timestamp_string;
use crate::scan::{ScanData, ScanOutcome, combo_value, set_common_settings, text_messages_of};
use crate::settings::combo_box::STRING_COMBO_BOX_ITEMS;
use crate::settings::model::SettingsCustom;
use crate::tabs::ActiveTab;

/// The size, name, folder and modification date of a file: the string columns shared by most tools.
fn file_columns(path: &Path, size: u64, modified_date: u64) -> RowContent {
    let (directory, file) = split_path(path);
    let strings = [format_size(size, BINARY), file, directory, get_dt_timestamp_string(modified_date)];
    (strings.to_vec(), integers(modified_date, size))
}

/// The integer columns shared by most tools: the modification date and the size, each in two halves.
fn integers(modified_date: u64, size: u64) -> Vec<i32> {
    let date = split_u64_into_i32s(modified_date);
    let size = split_u64_into_i32s(size);
    vec![date.0, date.1, size.0, size.1]
}

/// The integer columns of tools without a size: the modification date in two halves.
fn date_integers(modified_date: u64) -> Vec<i32> {
    let date = split_u64_into_i32s(modified_date);
    vec![date.0, date.1]
}

/// Keeps the tool for later actions and wraps what it found.
fn outcome<T>(tab: ActiveTab, tool: &T, rows: Vec<crate::rows::PlainRow>, summary: String, items_found: usize) -> ScanOutcome
where
    T: czkawka_core::common::tool_data::CommonData,
{
    let stopped = tool.get_stopped_search();
    let (critical, messages) = text_messages_of(tool);
    ScanOutcome {
        tab,
        rows,
        critical,
        messages,
        summary,
        stopped,
        items_found,
        groups: 0,
        chart: None,
    }
}

pub fn search_empty_folders(sd: &ScanData) -> (EmptyFolder, Vec<FolderEntry>) {
    let mut tool = EmptyFolder::new();
    set_common_settings(&mut tool, &sd.custom_settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));
    let entries = tool.get_empty_folder_list().values().cloned().collect();
    (tool, entries)
}

/// The name of a folder is the last part of its path; its folder is the part before.
#[must_use]
pub fn empty_folder_row(entry: &FolderEntry) -> RowContent {
    let (directory, name) = split_path(&entry.path);
    let strings = [name, directory, get_dt_timestamp_string(entry.modified_date)];
    (strings.to_vec(), date_integers(entry.modified_date))
}

pub fn run_empty_folders(sd: &ScanData) -> ScanOutcome {
    let (tool, entries) = search_empty_folders(sd);
    let info = tool.get_information();
    let rows = flat_rows(entries, |entry| empty_folder_row(&entry));
    let summary = flk!(
        "rust_found_empty_folders",
        items_found = info.number_of_empty_folders,
        time = format_time(info.scanning_time)
    );
    let stopped = tool.get_stopped_search();
    let (critical, messages) = text_messages_of(&tool);
    sd.shared_models.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).shared_empty_folders_state = Some(tool);
    ScanOutcome {
        tab: ActiveTab::EmptyFolders,
        rows,
        critical,
        messages,
        summary,
        stopped,
        items_found: info.number_of_empty_folders,
        groups: 0,
        chart: None,
    }
}

pub fn search_empty_files(sd: &ScanData) -> (EmptyFiles, Vec<FileEntry>) {
    let settings = &sd.custom_settings;
    let params = EmptyFilesParameters {
        search_zero_byte_content_files: settings.empty_files_sub_zero_byte_content,
        search_non_printable_content_files: settings.empty_files_sub_non_printable_content,
    };
    let mut tool = EmptyFiles::new(params);
    set_common_settings(&mut tool, settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));
    let entries = tool.get_empty_files().clone();
    (tool, entries)
}

pub fn run_empty_files(sd: &ScanData) -> ScanOutcome {
    let (tool, entries) = search_empty_files(sd);
    let info = tool.get_information();
    let rows = flat_rows(entries, |entry| file_columns(&entry.path, entry.size, entry.modified_date));
    let summary = flk!("rust_found_empty_files", items_found = info.number_of_empty_files, time = format_time(info.scanning_time));
    outcome(ActiveTab::EmptyFiles, &tool, rows, summary, info.number_of_empty_files)
}

pub fn search_big_files(sd: &ScanData) -> (BigFile, Vec<FileEntry>) {
    let settings = &sd.custom_settings;
    let mode = {
        let items = STRING_COMBO_BOX_ITEMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        combo_value(&settings.biggest_files_sub_method, &items.biggest_files_method)
    };
    let mut tool = BigFile::new(BigFileParameters::new(settings.biggest_files_sub_number_of_files.max(1) as usize, mode));
    set_common_settings(&mut tool, settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));
    let entries = tool.get_big_files().clone();
    (tool, entries)
}

pub fn run_big_files(sd: &ScanData) -> ScanOutcome {
    let (tool, entries) = search_big_files(sd);
    let info = tool.get_information();
    let size = entries.iter().map(|entry| entry.size).sum::<u64>();
    let rows = flat_rows(entries, |entry| file_columns(&entry.path, entry.size, entry.modified_date));
    let summary = flk!(
        "rust_found_big_files",
        items_found = info.number_of_real_files,
        size = format_size(size, BINARY),
        time = format_time(info.scanning_time)
    );
    outcome(ActiveTab::BigFiles, &tool, rows, summary, info.number_of_real_files)
}

pub fn search_temporary_files(sd: &ScanData) -> (Temporary, Vec<TemporaryFileEntry>) {
    let mut tool = Temporary::new(TemporaryParameters::default());
    set_common_settings(&mut tool, &sd.custom_settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));
    let entries = tool.get_temporary_files().clone();
    (tool, entries)
}

pub fn run_temporary_files(sd: &ScanData) -> ScanOutcome {
    let (tool, entries) = search_temporary_files(sd);
    let info = tool.get_information();
    let rows = flat_rows(entries, |entry| file_columns(&entry.path, entry.size, entry.modified_date));
    let summary = flk!(
        "rust_found_temporary_files",
        items_found = info.number_of_temporary_files,
        time = format_time(info.scanning_time)
    );
    outcome(ActiveTab::TemporaryFiles, &tool, rows, summary, info.number_of_temporary_files)
}

#[must_use]
pub fn symlink_row(entry: &SymlinksFileEntry) -> RowContent {
    let (directory, name) = split_path(&entry.path);
    let strings = [
        name,
        directory,
        entry.symlink_info.destination_path.to_string_lossy().to_string(),
        entry.symlink_info.type_of_error.translate(),
        get_dt_timestamp_string(entry.modified_date),
    ];
    (strings.to_vec(), date_integers(entry.modified_date))
}

pub fn search_invalid_symlinks(sd: &ScanData) -> (InvalidSymlinks, Vec<SymlinksFileEntry>) {
    let mut tool = InvalidSymlinks::new();
    set_common_settings(&mut tool, &sd.custom_settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));
    let entries = tool.get_invalid_symlinks().clone();
    (tool, entries)
}

pub fn run_invalid_symlinks(sd: &ScanData) -> ScanOutcome {
    let (tool, entries) = search_invalid_symlinks(sd);
    let info = tool.get_information();
    let rows = flat_rows(entries, |entry| symlink_row(&entry));
    let summary = flk!(
        "rust_found_invalid_symlinks",
        items_found = info.number_of_invalid_symlinks,
        time = format_time(info.scanning_time)
    );
    outcome(ActiveTab::InvalidSymlinks, &tool, rows, summary, info.number_of_invalid_symlinks)
}

/// The file types to check, from the settings. Empty when the user selected none.
#[must_use]
pub fn checked_types(settings: &SettingsCustom) -> CheckedTypes {
    let mut types = CheckedTypes::NONE;
    for (enabled, flag) in [
        (settings.broken_files_sub_pdf, CheckedTypes::PDF),
        (settings.broken_files_sub_audio, CheckedTypes::AUDIO),
        (settings.broken_files_sub_image, CheckedTypes::IMAGE),
        (settings.broken_files_sub_archive, CheckedTypes::ARCHIVE),
        (settings.broken_files_sub_video_ffprobe, CheckedTypes::VIDEO_FFPROBE),
        (settings.broken_files_sub_video_ffmpeg, CheckedTypes::VIDEO_FFMPEG),
        (settings.broken_files_sub_font, CheckedTypes::FONT),
        (settings.broken_files_sub_markup, CheckedTypes::MARKUP),
    ] {
        if enabled {
            types |= flag;
        }
    }
    types
}

#[must_use]
pub fn broken_file_row(entry: &BrokenEntry) -> RowContent {
    let (directory, name) = split_path(&entry.path);
    let strings = [
        name,
        directory,
        entry.get_error_string(),
        format_size(entry.size, BINARY),
        get_dt_timestamp_string(entry.modified_date),
    ];
    (strings.to_vec(), integers(entry.modified_date, entry.size))
}

pub fn search_broken_files(sd: &ScanData) -> (BrokenFiles, Vec<BrokenEntry>) {
    let mut tool = BrokenFiles::new(BrokenFilesParameters::new(checked_types(&sd.custom_settings)));
    set_common_settings(&mut tool, &sd.custom_settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));
    let entries = tool.get_broken_files().clone();
    (tool, entries)
}

pub fn run_broken_files(sd: &ScanData) -> ScanOutcome {
    if checked_types(&sd.custom_settings).is_empty() {
        return ScanOutcome {
            tab: ActiveTab::BrokenFiles,
            rows: Vec::new(),
            critical: Some(flk!("rust_no_file_type_selected")),
            messages: String::new(),
            summary: String::new(),
            stopped: false,
            items_found: 0,
            groups: 0,
            chart: None,
        };
    }
    let (tool, entries) = search_broken_files(sd);
    let info = tool.get_information();
    let size = entries.iter().map(|entry| entry.size).sum::<u64>();
    let rows = flat_rows(entries, |entry| broken_file_row(&entry));
    let summary = flk!(
        "rust_found_broken_files",
        items_found = info.number_of_broken_files,
        size = format_size(size, BINARY),
        time = format_time(info.scanning_time)
    );
    outcome(ActiveTab::BrokenFiles, &tool, rows, summary, info.number_of_broken_files)
}

#[must_use]
pub fn bad_extension_row(entry: &BadFileEntry) -> RowContent {
    let (directory, name) = split_path(&entry.path);
    let strings = [
        name,
        directory,
        entry.current_extension.clone(),
        entry.proper_extensions_group.clone(),
        entry.proper_extension.clone(),
    ];
    (strings.to_vec(), integers(entry.modified_date, entry.size))
}

pub fn search_bad_extensions(sd: &ScanData) -> (BadExtensions, Vec<BadFileEntry>) {
    let mut tool = BadExtensions::new(BadExtensionsParameters::new());
    set_common_settings(&mut tool, &sd.custom_settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));
    let entries = tool.get_bad_extensions_files().clone();
    (tool, entries)
}

pub fn run_bad_extensions(sd: &ScanData) -> ScanOutcome {
    let (tool, entries) = search_bad_extensions(sd);
    let info = tool.get_information();
    let rows = flat_rows(entries, |entry| bad_extension_row(&entry));
    let summary = flk!(
        "rust_found_bad_extensions",
        items_found = info.number_of_files_with_bad_extension,
        time = format_time(info.scanning_time)
    );
    outcome(ActiveTab::BadExtensions, &tool, rows, summary, info.number_of_files_with_bad_extension)
}

#[must_use]
pub fn bad_name_row(entry: &BadNameEntry) -> RowContent {
    let (directory, name) = split_path(&entry.path);
    let strings = [name, entry.new_name.clone(), directory];
    (strings.to_vec(), integers(entry.modified_date, entry.size))
}

pub fn search_bad_names(sd: &ScanData) -> (BadNames, Vec<BadNameEntry>) {
    let settings = &sd.custom_settings;
    let params = BadNamesParameters::new(NameIssues {
        uppercase_extension: settings.bad_names_sub_uppercase_extension,
        emoji_used: settings.bad_names_sub_emoji_used,
        space_at_start_or_end: settings.bad_names_sub_space_at_start_end,
        non_ascii_graphical: settings.bad_names_sub_non_ascii,
        restricted_charset_allowed: settings.bad_names_sub_restricted_charset_enabled.then(|| settings.bad_names_sub_restricted_charset.clone()),
        remove_duplicated_non_alphanumeric: settings.bad_names_sub_remove_duplicated,
    });
    let mut tool = BadNames::new(params);
    set_common_settings(&mut tool, settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));
    let entries = tool.get_bad_names_files().clone();
    (tool, entries)
}

pub fn run_bad_names(sd: &ScanData) -> ScanOutcome {
    let (tool, entries) = search_bad_names(sd);
    let info = tool.get_information();
    let rows = flat_rows(entries, |entry| bad_name_row(&entry));
    let summary = flk!(
        "rust_found_bad_names",
        items_found = info.number_of_files_with_bad_names,
        time = format_time(info.scanning_time)
    );
    outcome(ActiveTab::BadNames, &tool, rows, summary, info.number_of_files_with_bad_names)
}

/// Runs a tool on a worker thread and returns where its outcome will arrive.
macro_rules! spawn_list_tool {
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

spawn_list_tool!(spawn_empty_folders, run_empty_folders);
spawn_list_tool!(spawn_empty_files, run_empty_files);
spawn_list_tool!(spawn_big_files, run_big_files);
spawn_list_tool!(spawn_temporary_files, run_temporary_files);
spawn_list_tool!(spawn_invalid_symlinks, run_invalid_symlinks);
spawn_list_tool!(spawn_broken_files, run_broken_files);
spawn_list_tool!(spawn_bad_extensions, run_bad_extensions);
spawn_list_tool!(spawn_bad_names, run_bad_names);
