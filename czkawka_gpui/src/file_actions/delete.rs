//! Deleting or trashing the files the user selected.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use czkawka_core::common::fs_ops::{remove_folder_if_contains_only_empty_folders, remove_single_file};

/// What a removal did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Removal {
    /// Paths that are gone from their original place.
    pub removed: Vec<PathBuf>,
    /// Paths that are still there, with the reason.
    pub failed: Vec<(PathBuf, String)>,
}

impl Removal {
    #[must_use]
    pub fn is_success(&self) -> bool {
        self.failed.is_empty()
    }
}

/// Removes files, or moves them to the trash, in the given order.
///
/// With `dry_run` nothing is touched: every path is reported as checked and left in place.
/// Removal stops at the first path after `stop_flag` is set; what was done before is reported.
pub fn remove_files(paths: &[PathBuf], to_trash: bool, dry_run: bool, stop_flag: &AtomicBool) -> Removal {
    paths.iter().fold(Removal::default(), |mut removal, path| {
        if stop_flag.load(Ordering::Relaxed) {
            return removal;
        }
        if dry_run {
            removal.removed.push(path.clone());
            return removal;
        }
        match remove_one(path, to_trash) {
            Ok(()) => removal.removed.push(path.clone()),
            Err(reason) => removal.failed.push((path.clone(), reason)),
        }
        removal
    })
}

fn remove_one(path: &Path, to_trash: bool) -> Result<(), String> {
    let full_path = path.to_string_lossy().to_string();
    if path.is_dir() {
        remove_folder_if_contains_only_empty_folders(&full_path, to_trash)
    } else {
        remove_single_file(&full_path, to_trash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str, count: usize) -> Vec<PathBuf> {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../target")
            .join(format!("czkawka_gpui_delete_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        (0..count)
            .map(|index| {
                let path = root.join(format!("file-{index}.txt"));
                std::fs::write(&path, format!("content {index}")).unwrap();
                path
            })
            .collect()
    }

    fn cleanup(paths: &[PathBuf]) {
        if let Some(root) = paths.first().and_then(|path| path.parent()) {
            let _ = std::fs::remove_dir_all(root);
        }
    }

    #[test]
    fn dry_run_leaves_every_file_in_place() {
        let paths = tree("dry", 4);
        let removal = remove_files(&paths, true, true, &AtomicBool::new(false));

        assert!(removal.is_success());
        assert_eq!(removal.removed.len(), 4);
        assert!(paths.iter().all(|path| path.is_file()), "a dry run must not touch any file");
        cleanup(&paths);
    }

    #[test]
    fn delete_removes_exactly_the_selected_files() {
        let mut paths = tree("delete", 5);
        let untouched = paths.pop().expect("the tree has files");
        let removal = remove_files(&paths, false, false, &AtomicBool::new(false));

        assert!(removal.is_success(), "{:?}", removal.failed);
        assert_eq!(removal.removed.len(), 4);
        assert!(paths.iter().all(|path| !path.exists()), "every selected file is gone");
        assert!(untouched.is_file(), "a file that was not selected stays");
        cleanup(&paths);
    }

    #[test]
    fn trash_moves_the_selected_files_out_of_place() {
        let paths = tree("trash", 3);
        let removal = remove_files(&paths, true, false, &AtomicBool::new(false));

        assert!(removal.is_success(), "{:?}", removal.failed);
        assert!(paths.iter().all(|path| !path.exists()), "every trashed file left its place");
        cleanup(&paths);
    }

    #[test]
    fn a_missing_file_is_reported_and_the_others_are_still_removed() {
        let mut paths = tree("missing", 3);
        std::fs::remove_file(paths.pop().expect("the tree has files")).unwrap();
        let ghost = paths[0].with_file_name("ghost.txt");
        let mut selected = paths.clone();
        selected.push(ghost.clone());
        let removal = remove_files(&selected, false, false, &AtomicBool::new(false));

        assert_eq!(removal.removed.len(), paths.len());
        assert_eq!(removal.failed.len(), 1);
        assert_eq!(removal.failed.first().map(|(path, _)| path), Some(&ghost));
    }

    #[test]
    fn a_set_stop_flag_removes_nothing() {
        let paths = tree("stop", 2);
        let removal = remove_files(&paths, false, false, &AtomicBool::new(true));

        assert_eq!(removal, Removal::default());
        assert!(paths.iter().all(|path| path.is_file()));
        cleanup(&paths);
    }
}
