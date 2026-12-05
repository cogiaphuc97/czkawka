//! Tests of the eight list tools on a generated tree, against the counts `czkawka_cli` reports
//! for the same tree and settings. Run with `cargo test -p czkawka_gpui`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex as StdMutex;
use std::time::Duration;

use crate::columns::{columns, row_path};
use crate::scan::{ScanData, ScanOutcome, list_tools};
use crate::settings::model::SettingsCustom;
use crate::shared_models::SharedModels;
use crate::tabs::ActiveTab;

static SCAN_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Writes the test tree, the same one `/tmp/feas/gen_tools_tree.py` writes for the CLI runs.
/// Empty folders, zero-byte files, big files, temporary files, symlinks to missing targets,
/// broken files, a file with a wrong extension and a file with an uppercase extension.
fn write_tree(root: &Path) {
    let write = |relative: &str, data: &[u8]| {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().expect("every file has a folder")).unwrap();
        std::fs::write(path, data).unwrap();
    };
    for index in 0..12 {
        let folder = if index % 3 == 0 {
            format!("empty/folder-{index:02}/deep")
        } else {
            format!("empty/folder-{index:02}")
        };
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    for index in 0..30 {
        write(&format!("zero/dir{}/zero-{index:02}.bin", index % 4), b"");
    }
    for index in 0..25_u8 {
        write(&format!("big/big-{index:02}.bin"), &vec![index; 300_000 + index as usize * 10_000]);
    }
    for suffix in [".tmp", ".bak", ".part", "~"] {
        for index in 0..5 {
            write(&format!("temp/dir{index}/notes-{index}{suffix}"), &vec![b'x'; 20_000]);
        }
    }
    std::fs::create_dir_all(root.join("links")).unwrap();
    for index in 0..15 {
        let _ = std::os::unix::fs::symlink(format!("../missing-{index:02}.target"), root.join("links").join(format!("link-{index:02}")));
    }
    // A valid PNG, a PNG with a header chunk whose length is wrong, and a zip that stops at its
    // signature. `PNG` is the file `gen_tools_tree.py` writes.
    write("broken/ok.png", PNG);
    write("broken/broken.png", b"\x89PNG\r\n\x1a\n\x00\x00\x00\x04IHDR\x00\x00\x00\x00");
    write("broken/broken.zip", b"PK\x03\x04\x00\x00\x00\x00\x00\x00\x00\x00\x00");
    write("ext/photo.txt", PNG);
    write("ext/plain.txt", &vec![b'a'; 20_000]);
    write("names/Report.PDF", &vec![b'a'; 20_000]);
    write("names/readme.md", &vec![b'a'; 20_000]);
}

/// A valid PNG of one pixel.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\x9cc\xf8\xcf\xc0\x00\x00\x03\x01\x01\x00\xc9\xfe\x92\xef\x00\x00\x00\x00IEND\xaeB`\x82";

fn tree_root(name: &str) -> PathBuf {
    super::tests::set_config_path_once();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../target")
        .join(format!("czkawka_gpui_list_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write_tree(&root);
    root
}

/// The settings of the CLI runs: no size limit, every broken file type but video, only the
/// uppercase extension checked in names, the 50 biggest files.
fn settings_for(root: &Path) -> SettingsCustom {
    SettingsCustom {
        included_paths: vec![root.to_path_buf()],
        included_paths_referenced: Vec::new(),
        excluded_paths: Vec::new(),
        excluded_items: String::new(),
        minimum_file_size: 0,
        use_cache: false,
        biggest_files_sub_method: "biggest".into(),
        biggest_files_sub_number_of_files: 50,
        broken_files_sub_pdf: true,
        broken_files_sub_audio: true,
        broken_files_sub_image: true,
        broken_files_sub_archive: true,
        broken_files_sub_font: true,
        broken_files_sub_markup: true,
        broken_files_sub_video_ffprobe: false,
        broken_files_sub_video_ffmpeg: false,
        bad_names_sub_uppercase_extension: true,
        bad_names_sub_emoji_used: false,
        bad_names_sub_space_at_start_end: false,
        bad_names_sub_non_ascii: false,
        bad_names_sub_restricted_charset_enabled: false,
        bad_names_sub_remove_duplicated: false,
        ..SettingsCustom::default()
    }
}

fn run(tab: ActiveTab, root: &Path) -> ScanOutcome {
    let (progress_sender, progress_receiver) = crossbeam_channel::unbounded();
    let data = ScanData {
        progress_sender,
        progress_receiver,
        stop_flag: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        custom_settings: settings_for(root),
        shared_models: Arc::new(StdMutex::new(SharedModels::new())),
    };
    let receiver = match tab {
        ActiveTab::EmptyFolders => list_tools::spawn_empty_folders(data),
        ActiveTab::EmptyFiles => list_tools::spawn_empty_files(data),
        ActiveTab::BigFiles => list_tools::spawn_big_files(data),
        ActiveTab::TemporaryFiles => list_tools::spawn_temporary_files(data),
        ActiveTab::InvalidSymlinks => list_tools::spawn_invalid_symlinks(data),
        ActiveTab::BrokenFiles => list_tools::spawn_broken_files(data),
        ActiveTab::BadExtensions => list_tools::spawn_bad_extensions(data),
        ActiveTab::BadNames => list_tools::spawn_bad_names(data),
        other => panic!("{other:?} is not one of the eight list tools"),
    };
    receiver.recv_timeout(Duration::from_secs(180)).expect("the scan did not finish in time")
}

/// What `czkawka_cli` printed for the tree (commands in `progress.txt`, iteration 13).
const CLI_COUNTS: [(ActiveTab, usize, &str); 8] = [
    (ActiveTab::EmptyFolders, 1, "czkawka_cli empty-folders -d <tree>"),
    (ActiveTab::EmptyFiles, 30, "czkawka_cli empty-files -d <tree>"),
    (ActiveTab::BigFiles, 50, "czkawka_cli big -d <tree> -n 50"),
    (ActiveTab::TemporaryFiles, 20, "czkawka_cli temp -d <tree>"),
    (ActiveTab::InvalidSymlinks, 15, "czkawka_cli symlinks -d <tree>"),
    (ActiveTab::BrokenFiles, 3, "czkawka_cli broken -d <tree>"),
    (ActiveTab::BadExtensions, 1, "czkawka_cli ext -d <tree>"),
    (ActiveTab::BadNames, 1, "czkawka_cli bad-names -d <tree> -u"),
];

#[test]
fn every_list_tool_lists_what_the_cli_lists() {
    let _guard = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree_root("all");

    for (tab, cli_count, command) in CLI_COUNTS {
        let outcome = run(tab, &root);

        assert!(outcome.critical.is_none(), "{tab:?}: {:?} ({command})", outcome.critical);
        assert!(!outcome.stopped, "{tab:?} was stopped ({command})");
        assert_eq!(outcome.rows.len(), cli_count, "{tab:?}: rows against `{command}`");
        assert_eq!(outcome.items_found, cli_count, "{tab:?}: items found against `{command}`");
        assert_eq!(outcome.groups, 0, "{tab:?} has no groups");
        assert!(!outcome.summary.is_empty(), "{tab:?} has a summary");
        for row in &outcome.rows {
            let width = columns(tab).len() - 1;
            assert_eq!(row.content().0.len(), width, "{tab:?}: a row has {width} text columns");
            assert!(!row.is_header(), "{tab:?} lists files without headers");
            assert!(row_path(tab, row).is_some(), "{tab:?}: every row names a path");
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_50_biggest_files_are_the_biggest_ones() {
    let _guard = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree_root("big");
    let outcome = run(ActiveTab::BigFiles, &root);

    let paths: Vec<String> = outcome
        .rows
        .iter()
        .filter_map(|row| row_path(ActiveTab::BigFiles, row))
        .map(|path| path.to_string_lossy().to_string())
        .collect();
    assert!(paths[0].ends_with("/big/big-24.bin"), "the biggest file comes first: {}", paths[0]);
    assert!(
        paths.iter().all(|path| !path.contains("/zero/") && !path.contains("/links/")),
        "empty files and links are not among the biggest"
    );
    assert_eq!(paths.iter().filter(|path| path.contains("/big/")).count(), 25, "every big file is listed");
    let plain: String = outcome.summary.chars().filter(char::is_ascii).collect();
    assert!(plain.contains("50 big files"), "{}", outcome.summary);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_invalid_symlink_row_names_its_link_its_target_and_the_error() {
    let _guard = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree_root("links");
    let outcome = run(ActiveTab::InvalidSymlinks, &root);

    let first = outcome.rows.first().expect("the tree has invalid symlinks");
    let strings = &first.content().0;
    assert!(strings[0].starts_with("link-"), "the first column is the link name: {strings:?}");
    assert!(strings[2].contains("missing-"), "the third column is the missing target: {strings:?}");
    assert!(!strings[3].is_empty(), "the fourth column says what is wrong");
    let path = row_path(ActiveTab::InvalidSymlinks, first).expect("the row names its link");
    assert!(path.is_symlink(), "{}", path.display());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn broken_files_without_a_selected_type_is_an_error_not_a_scan() {
    let root = tree_root("none");
    let mut settings = settings_for(&root);
    settings.broken_files_sub_pdf = false;
    settings.broken_files_sub_audio = false;
    settings.broken_files_sub_image = false;
    settings.broken_files_sub_archive = false;
    settings.broken_files_sub_font = false;
    settings.broken_files_sub_markup = false;

    let outcome = list_tools::run_broken_files(&ScanData {
        progress_sender: crossbeam_channel::unbounded().0,
        progress_receiver: crossbeam_channel::unbounded().1,
        stop_flag: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        custom_settings: settings,
        shared_models: Arc::new(StdMutex::new(SharedModels::new())),
    });

    assert!(outcome.critical.is_some(), "the user must pick a file type");
    assert!(outcome.rows.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}
