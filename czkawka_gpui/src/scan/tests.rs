//! Tests of the duplicate search on a generated tree. Run with `cargo test -p czkawka_gpui`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex as StdMutex;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use czkawka_core::common::config_cache_path::set_config_cache_path;
use czkawka_core::tools::duplicate::DuplicateEntry;

use crate::rows::PlainRow;
use crate::scan::duplicate::{self, row_file_path, row_size};
use crate::scan::{ScanData, ScanOutcome};
use crate::settings::model::SettingsCustom;
use crate::shared_models::SharedModels;

const GROUPS: usize = 200;
const COPIES: usize = 5;
const UNIQUE: usize = 100;
/// Above the default minimal file size of 16 KB.
const FILE_SIZE: usize = 20_000;

fn tree_root(name: &str) -> PathBuf {
    // Each test gets its own tree, because tests run in parallel.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../target")
        .join(format!("czkawka_gpui_duplicate_{name}_{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    set_config_path_once();
    root
}

/// The core allows the configuration path to be set once per process.
pub(super) fn set_config_path_once() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        set_config_cache_path("Czkawka", "czkawka_gpui_test");
    });
}

/// Scans share the core's cache folder, so only one test tree is scanned at a time.
pub(super) static SCAN_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn remove_tree(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
}

/// Writes the test tree: `GROUPS` directories, each with `COPIES` identical files that also exist
/// nowhere else, plus `UNIQUE` files with their own content.
fn write_tree(root: &Path) {
    for group in 0..GROUPS {
        let content = vec![(group % 251) as u8; FILE_SIZE];
        for copy in 0..COPIES {
            let directory = root.join(format!("group-{group:04}")).join(format!("copy-{copy}"));
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(directory.join(format!("file-{group}.bin")), &content).unwrap();
        }
    }
    let unique_directory = root.join("unique");
    std::fs::create_dir_all(&unique_directory).unwrap();
    for index in 0..UNIQUE {
        let content: Vec<u8> = (0..FILE_SIZE).map(|position| ((index * 7 + position / 97) % 251) as u8).collect();
        std::fs::write(unique_directory.join(format!("unique-{index}.bin")), content).unwrap();
    }
}

pub(super) fn scan_data(_root: &Path, settings: SettingsCustom) -> ScanData {
    let (progress_sender, progress_receiver) = crossbeam_channel::unbounded();
    ScanData {
        progress_sender,
        progress_receiver,
        stop_flag: Arc::new(AtomicBool::new(false)),
        custom_settings: settings,
        shared_models: Arc::new(StdMutex::new(SharedModels::new())),
    }
}

pub(super) fn settings_for(root: &Path) -> SettingsCustom {
    SettingsCustom {
        included_paths: vec![root.to_path_buf()],
        included_paths_referenced: Vec::new(),
        excluded_paths: Vec::new(),
        use_cache: false,
        ..SettingsCustom::default()
    }
}

fn run(root: &Path) -> ScanOutcome {
    let data = scan_data(root, settings_for(root));
    let receiver = duplicate::spawn(data);
    receiver.recv_timeout(Duration::from_secs(120)).expect("the scan did not finish in time")
}

fn item_paths(rows: &[PlainRow]) -> Vec<String> {
    rows.iter()
        .filter(|row| !row.is_header())
        .filter_map(|row| row_file_path(&row.content().0))
        .map(|path| path.to_string_lossy().to_string())
        .collect()
}

#[test]
fn the_outcome_arrives_while_a_stop_is_requested() {
    let _guard = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree_root("sizes");
    write_tree(&root);
    let data = scan_data(&root, settings_for(&root));
    let stop_flag = Arc::clone(&data.stop_flag);
    let receiver = duplicate::spawn(data);
    // Ask to stop the whole time the scan runs. `set_common_settings` clears the flag once at
    // the start, so a scan that finishes first is complete; either way the outcome must arrive.
    let deadline = Duration::from_secs(120);
    let started = std::time::Instant::now();
    let outcome = loop {
        stop_flag.store(true, std::sync::atomic::Ordering::SeqCst);
        match receiver.recv_timeout(Duration::from_millis(5)) {
            Ok(outcome) => break outcome,
            Err(_) if started.elapsed() < deadline => {}
            Err(_) => panic!("the scan did not answer while a stop was requested"),
        }
    };
    assert!(outcome.critical.is_none(), "{:?}", outcome.critical);
    if !outcome.stopped {
        assert_eq!(outcome.groups, GROUPS, "a scan that was not stopped must be complete");
    }
    remove_tree(&root);
}

#[test]
fn a_stop_after_the_first_progress_hands_back_what_was_found_so_far() {
    let _guard = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree_root("partial");
    write_tree(&root);
    let data = scan_data(&root, settings_for(&root));
    let progress = data.progress_receiver.clone();
    let stop_flag = Arc::clone(&data.stop_flag);
    let receiver = duplicate::spawn(data);
    // Let the scan collect its files and stop it when it starts to hash.
    let deadline = std::time::Instant::now() + Duration::from_secs(120);
    while !stop_flag.load(std::sync::atomic::Ordering::SeqCst) {
        if let Ok(progress) = progress.recv_timeout(Duration::from_millis(5))
            && matches!(progress.stage, czkawka_core::common::progress_data::ToolStage::Duplicate(_))
        {
            stop_flag.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        assert!(std::time::Instant::now() < deadline, "the scan never reached the duplicate stages");
    }
    let outcome = receiver.recv_timeout(Duration::from_secs(120)).expect("the stopped scan did not answer");

    assert!(outcome.critical.is_none(), "{:?}", outcome.critical);
    assert!(outcome.stopped, "the outcome reports the stop");
    assert_eq!(outcome.rows.len(), 0, "the core drops the groups of a stopped search");
    assert!(!outcome.summary.is_empty(), "the view gets a sentence that explains the empty table");
    remove_tree(&root);
}

#[test]
fn prepare_row_splits_the_path_into_folder_and_name() {
    let entry = DuplicateEntry {
        path: PathBuf::from("/home/user/Music/song.mp3"),
        size: 4096,
        modified_date: 1_700_000_000,
        hash: String::new(),
    };
    let (strings, integers) = duplicate::prepare_row(&entry);

    assert_eq!(strings.first().map(String::as_str), Some("4 KiB"));
    assert_eq!(strings.get(1).map(String::as_str), Some("song.mp3"));
    assert_eq!(strings.get(2).map(String::as_str), Some("/home/user/Music"));
    assert_eq!(row_size(&integers), Some(4096));
}

#[test]
fn finds_every_group_and_every_copy() {
    let _guard = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree_root("groups");
    write_tree(&root);
    let outcome = run(&root);

    assert!(outcome.critical.is_none(), "{:?}", outcome.critical);
    assert!(!outcome.stopped);
    assert_eq!(outcome.groups, GROUPS, "200 groups of identical files");
    assert_eq!(outcome.items_found, GROUPS * (COPIES - 1), "every copy but one per group is a duplicate");
    remove_tree(&root);
}

#[test]
fn rows_hold_a_header_per_group_and_an_item_per_file() {
    let _guard = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree_root("rows");
    write_tree(&root);
    let outcome = run(&root);

    let headers = outcome.rows.iter().filter(|row| row.is_header()).count();
    assert_eq!(headers, GROUPS);
    assert_eq!(outcome.rows.len(), GROUPS + GROUPS * COPIES);
    let paths = item_paths(&outcome.rows);
    assert_eq!(paths.len(), GROUPS * COPIES);
    assert!(paths.iter().all(|path| Path::new(path).is_file()), "every row names an existing file");
    remove_tree(&root);
}

#[test]
fn every_item_row_has_its_size_in_the_integer_columns() {
    let _guard = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree_root("sizes");
    write_tree(&root);
    let outcome = run(&root);

    let rows: Vec<_> = outcome.rows.iter().filter(|row| !row.is_header()).collect();
    assert_eq!(rows.len(), GROUPS * COPIES, "outcome: {:?} {:?} {:?}", outcome.summary, outcome.messages, outcome.critical);
    let odd_one_out = rows.iter().find(|row| row_size(&row.content().1) != Some(FILE_SIZE as u64));
    if let Some(row) = odd_one_out {
        panic!("a row has another size: integers {:?}, strings {:?}", row.content().1, row.content().0);
    }
    remove_tree(&root);
}
