//! The duplicate files tool: searching, building its rows and running it on a worker thread.

use std::path::{Path, PathBuf};

use chrono::{Local, TimeZone, Utc};
use crossbeam_channel::Receiver;
use czkawka_core::common::consts::DEFAULT_THREAD_SIZE;
use czkawka_core::common::formatting::format_time;
use czkawka_core::common::model::CheckingMethod;
use czkawka_core::common::path_utils::{split_path, split_path_compare};
use czkawka_core::common::tool_data::CommonData;
use czkawka_core::common::traits::{ResultEntry as _, Search as _};
use czkawka_core::tools::duplicate::{DuplicateEntry, DuplicateFinder, DuplicateFinderParameters};
use humansize::{BINARY, format_size};
use rayon::prelude::*;

use crate::common::{IntDataDuplicateFiles, MAX_INT_DATA_DUPLICATE_FILES, MAX_STR_DATA_DUPLICATE_FILES, StrDataDuplicateFiles, connect_i32_into_u64, split_u64_into_i32s};
use crate::flk;
use crate::rows::{RowContent, grouped_rows};
use crate::scan::{ScanData, ScanOutcome, combo_value, set_common_settings, text_messages_of};
use crate::settings::combo_box::STRING_COMBO_BOX_ITEMS;
use crate::tabs::ActiveTab;

/// The groups a duplicate search found, with what the tool reported about them.
#[derive(Debug)]
pub struct DuplicateGroups {
    /// One entry per group: the reference file when reference folders are used, then its files.
    pub groups: Vec<(Option<DuplicateEntry>, Vec<DuplicateEntry>)>,
    pub duplicates_number: usize,
    pub groups_number: usize,
    pub lost_space: u64,
    /// How long the search took.
    pub scanning_time: std::time::Duration,
}

/// Runs the duplicate search. The tool itself is returned so it can be kept for later actions.
pub fn search(sd: &ScanData) -> (DuplicateFinder, DuplicateGroups) {
    let (hash_type, check_method) = {
        let items = STRING_COMBO_BOX_ITEMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        (
            combo_value(&sd.custom_settings.duplicates_sub_available_hash_type, &items.duplicates_hash_type),
            combo_value(&sd.custom_settings.duplicates_sub_check_method, &items.duplicates_check_method),
        )
    };

    let params = DuplicateFinderParameters::new(
        check_method,
        hash_type,
        sd.custom_settings.duplicate_use_prehash,
        sd.custom_settings.duplicate_minimal_hash_cache_size as u64,
        sd.custom_settings.duplicate_minimal_prehash_cache_size as u64,
        sd.custom_settings.duplicates_sub_name_case_sensitive,
    );
    let mut tool = DuplicateFinder::new(params);

    set_common_settings(&mut tool, &sd.custom_settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));

    let mut groups = if tool.get_use_reference() {
        match tool.get_params().check_method {
            CheckingMethod::Hash => tool
                .get_files_with_identical_hashes_referenced()
                .values()
                .flatten()
                .cloned()
                .map(|(original, other)| (Some(original), other))
                .collect::<Vec<_>>(),
            CheckingMethod::Name | CheckingMethod::Size | CheckingMethod::SizeName => {
                let values: Vec<_> = match tool.get_params().check_method {
                    CheckingMethod::Name => tool.get_files_with_identical_name_referenced().values().cloned().collect(),
                    CheckingMethod::Size => tool.get_files_with_identical_size_referenced().values().cloned().collect(),
                    CheckingMethod::SizeName => tool.get_files_with_identical_size_names_referenced().values().cloned().collect(),
                    _ => unreachable!("the method was matched by the outer arm"),
                };
                values.into_iter().map(|(original, other)| (Some(original), other)).collect::<Vec<_>>()
            }
            _ => unreachable!("The duplicate tool never searches with this method"),
        }
    } else {
        match tool.get_params().check_method {
            CheckingMethod::Hash => tool.get_files_sorted_by_hash().values().flatten().cloned().map(|items| (None, items)).collect::<Vec<_>>(),
            CheckingMethod::Name | CheckingMethod::Size | CheckingMethod::SizeName => {
                let values: Vec<_> = match tool.get_params().check_method {
                    CheckingMethod::Name => tool.get_files_sorted_by_names().values().cloned().collect(),
                    CheckingMethod::Size => tool.get_files_sorted_by_size().values().cloned().collect(),
                    CheckingMethod::SizeName => tool.get_files_sorted_by_size_name().values().cloned().collect(),
                    _ => unreachable!("the method was matched by the outer arm"),
                };
                values.into_iter().map(|items| (None, items)).collect::<Vec<_>>()
            }
            _ => unreachable!("The duplicate tool never searches with this method"),
        }
    };

    for (_, files) in &mut groups {
        files.par_sort_unstable_by(|a, b| split_path_compare(a.path.as_path(), b.path.as_path()));
    }

    let info = tool.get_information();
    let (duplicates_number, groups_number, lost_space) = match tool.get_check_method() {
        CheckingMethod::Hash => (info.number_of_duplicated_files_by_hash, info.number_of_groups_by_hash, info.lost_space_by_hash),
        CheckingMethod::Name => (info.number_of_duplicated_files_by_name, info.number_of_groups_by_name, 0),
        CheckingMethod::Size => (info.number_of_duplicated_files_by_size, info.number_of_groups_by_size, info.lost_space_by_size),
        CheckingMethod::SizeName => (info.number_of_duplicated_files_by_size_name, info.number_of_groups_by_size_name, info.lost_space_by_size),
        _ => unreachable!("The duplicate tool never counts with this method"),
    };

    (
        tool,
        DuplicateGroups {
            groups,
            duplicates_number,
            groups_number,
            lost_space,
            scanning_time: info.scanning_time,
        },
    )
}

/// The columns of one duplicate file, in the order of `StrDataDuplicateFiles`.
#[must_use]
pub fn prepare_row(entry: &DuplicateEntry) -> RowContent {
    let (directory, file) = split_path(entry.get_path());
    let strings: [String; MAX_STR_DATA_DUPLICATE_FILES] = [format_size(entry.size, BINARY), file, directory, get_dt_timestamp_string(entry.get_modified_date())];
    let modification = split_u64_into_i32s(entry.get_modified_date());
    let size = split_u64_into_i32s(entry.size);
    let integers: [i32; MAX_INT_DATA_DUPLICATE_FILES] = [modification.0, modification.1, size.0, size.1];
    (strings.to_vec(), integers.to_vec())
}

/// The table rows of the groups. The last group comes first, as in Krokiet.
#[must_use]
pub fn rows(groups: &[(Option<DuplicateEntry>, Vec<DuplicateEntry>)]) -> Vec<crate::rows::PlainRow> {
    grouped_rows(groups.iter().rev().cloned().collect(), |entry| prepare_row(&entry))
}

/// Runs the search on a worker thread and returns where its outcome will arrive.
pub fn spawn(sd: ScanData) -> Receiver<ScanOutcome> {
    let (sender, receiver) = crossbeam_channel::bounded(1);
    std::thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let outcome = run(&sd);
            let _ = sender.send(outcome);
        })
        .expect("A scan thread could not be started, so nothing can be searched");
    receiver
}

fn run(sd: &ScanData) -> ScanOutcome {
    let (tool, found) = search(sd);
    let (critical, messages) = text_messages_of(&tool);
    let stopped = tool.get_stopped_search();
    sd.shared_models.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).shared_duplication_state = Some(tool);

    let rows = rows(&found.groups);

    let summary = if critical.is_some() {
        String::new()
    } else if stopped && rows.is_empty() {
        // The core drops what it collected when the search is stopped, so there is nothing to list.
        flk!("scan_stopped_without_result")
    } else if found.lost_space > 0 {
        flk!(
            "rust_found_duplicate_files",
            items_found = found.duplicates_number,
            groups = found.groups_number,
            size = format_size(found.lost_space, BINARY),
            time = format_time(found.scanning_time)
        )
    } else {
        flk!(
            "rust_found_duplicate_files_no_lost_space",
            items_found = found.duplicates_number,
            groups = found.groups_number,
            time = format_time(found.scanning_time)
        )
    };

    ScanOutcome {
        tab: ActiveTab::DuplicateFiles,
        rows,
        critical,
        messages,
        summary,
        stopped,
        items_found: found.duplicates_number,
        groups: found.groups_number,
        chart: None,
    }
}

/// `YYYY-MM-DD HH:MM:SS` in the local time zone.
#[must_use]
pub fn get_dt_timestamp_string(timestamp: u64) -> String {
    let dt_local = Utc.timestamp_opt(timestamp as i64, 0).single().unwrap_or_default().with_timezone(&Local);
    dt_local.format("%Y-%m-%d %H:%M:%S").to_string()
}

/// Size of a file from the two integer columns of a row.
#[must_use]
pub fn row_size(integers: &[i32]) -> Option<u64> {
    let first = integers.get(IntDataDuplicateFiles::SizePart1 as usize).copied()?;
    let second = integers.get(IntDataDuplicateFiles::SizePart2 as usize).copied()?;
    Some(connect_i32_into_u64(first, second))
}

/// The folder of a file from the string columns of a row.
#[must_use]
pub fn row_folder(strings: &[String]) -> Option<&str> {
    strings.get(StrDataDuplicateFiles::Path as usize).map(String::as_str)
}

/// The full path of a file: its folder and its name from the string columns of a row.
#[must_use]
pub fn row_file_path(strings: &[String]) -> Option<PathBuf> {
    let name = strings.get(StrDataDuplicateFiles::Name as usize)?;
    Some(Path::new(row_folder(strings)?).join(name))
}
