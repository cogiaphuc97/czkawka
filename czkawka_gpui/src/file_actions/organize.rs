//! Renaming, moving and creating files from the dialogs. Each action reports what it did and
//! why a file was left alone; nothing overwrites a file that already exists.

use std::path::{Path, PathBuf};

/// What an action did: the files it changed and the files it left alone, with the reason.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub done: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, String)>,
}

impl Report {
    /// Runs `action` for every path and collects what it reports.
    fn collect(paths: &[PathBuf], action: impl Fn(&Path) -> Result<(), String>) -> Self {
        let mut report = Self::default();
        for path in paths {
            match action(path) {
                Ok(()) => report.done.push(path.clone()),
                Err(reason) => report.failed.push((path.clone(), reason)),
            }
        }
        report
    }

    /// The number of paths the action was given.
    #[must_use]
    pub fn total(&self) -> usize {
        self.done.len() + self.failed.len()
    }
}

/// Why a new name cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenameError {
    /// The name is empty or holds a path separator.
    Invalid,
    /// The name is the one the file has.
    Same,
    /// Another file of the folder has that name.
    Exists,
}

impl RenameError {
    /// The Fluent key of the sentence that explains it.
    #[must_use]
    pub fn message_key(self) -> &'static str {
        match self {
            Self::Invalid => "rust_rename_single_invalid_name",
            Self::Same => "rust_rename_single_same_name",
            Self::Exists => "rust_rename_single_target_exists",
        }
    }
}

/// The path of `path` under its new name in the same folder.
pub fn renamed(path: &Path, new_name: &str) -> Result<PathBuf, RenameError> {
    if new_name.is_empty() || new_name.contains(['/', '\\']) || new_name == "." || new_name == ".." {
        return Err(RenameError::Invalid);
    }
    let target = path.with_file_name(new_name);
    if target == path {
        return Err(RenameError::Same);
    }
    if target.exists() {
        return Err(RenameError::Exists);
    }
    Ok(target)
}

/// Renames files. A pair whose target exists is left alone.
pub fn rename(pairs: &[(PathBuf, PathBuf)]) -> Report {
    let mut report = Report::default();
    for (from, to) in pairs {
        let result = if to.exists() {
            Err("target exists".to_string())
        } else {
            std::fs::rename(from, to).map_err(|error| error.to_string())
        };
        match result {
            Ok(()) => report.done.push(from.clone()),
            Err(reason) => report.failed.push((from.clone(), reason)),
        }
    }
    report
}

/// Moves files into `destination`, or copies them there. A file whose name is taken in the
/// destination is left alone. A folder is only moved, never copied.
pub fn move_files(paths: &[PathBuf], destination: &Path, copy: bool) -> Report {
    Report::collect(paths, |path| {
        if !destination.is_dir() {
            return Err(format!("{} is not a folder", destination.display()));
        }
        let Some(name) = path.file_name() else {
            return Err("The path names no file".to_string());
        };
        let target = destination.join(name);
        if target.exists() {
            return Err(format!("{} already exists", target.display()));
        }
        match std::fs::rename(path, &target) {
            Ok(()) => Ok(()),
            // Another disk refuses a rename; a copy and a removal do the same there.
            Err(_) if copy && path.is_file() => {
                std::fs::copy(path, &target).map_err(|error| error.to_string())?;
                std::fs::remove_file(path).map_err(|error| error.to_string())
            }
            Err(reason) if copy && path.is_dir() => Err(format!("The folder cannot be copied: {reason}")),
            Err(error) => Err(error.to_string()),
        }
    })
}

/// Creates the folders; a folder may already exist, its parent folders are created with it.
pub fn create_directories(paths: &[PathBuf]) -> Report {
    Report::collect(paths, |path| std::fs::create_dir_all(path).map_err(|error| error.to_string()))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing, reason = "tests read lists by position")]

    use super::*;

    fn tree(name: &str) -> PathBuf {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../target")
            .join(format!("czkawka_gpui_organize_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn a_new_name_is_checked_before_anything_changes() {
        let root = tree("name");
        std::fs::write(root.join("old.txt"), "a").unwrap();
        std::fs::write(root.join("taken.txt"), "b").unwrap();
        let old = root.join("old.txt");

        assert_eq!(renamed(&old, "old.txt"), Err(RenameError::Same));
        assert_eq!(renamed(&old, ""), Err(RenameError::Invalid));
        assert_eq!(renamed(&old, "a/b.txt"), Err(RenameError::Invalid));
        assert_eq!(renamed(&old, ".."), Err(RenameError::Invalid));
        assert_eq!(renamed(&old, "taken.txt"), Err(RenameError::Exists));
        assert_eq!(renamed(&old, "new.txt"), Ok(root.join("new.txt")));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn files_are_renamed_and_a_taken_name_is_reported() {
        let root = tree("rename");
        std::fs::write(root.join("a.txt"), "a").unwrap();
        std::fs::write(root.join("b.txt"), "b").unwrap();

        let report = rename(&[(root.join("a.txt"), root.join("renamed.txt")), (root.join("b.txt"), root.join("renamed.txt"))]);

        assert!(root.join("renamed.txt").exists() && !root.join("a.txt").exists(), "the first file is renamed");
        assert!(root.join("b.txt").exists(), "the second stays, its new name was taken meanwhile");
        assert_eq!(report.done, [root.join("a.txt")]);
        assert_eq!(report.failed.len(), 1);
        assert_eq!(report.total(), 2);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn files_move_into_a_folder_and_stay_when_their_name_is_taken() {
        let root = tree("move");
        let from = root.join("from");
        let to = root.join("to");
        std::fs::create_dir_all(from.join("inner")).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(from.join("one.txt"), "1").unwrap();
        std::fs::write(from.join("two.txt"), "2").unwrap();
        std::fs::write(to.join("two.txt"), "other").unwrap();

        let report = move_files(&[from.join("one.txt"), from.join("two.txt"), from.join("inner")], &to, false);

        assert!(to.join("one.txt").exists() && !from.join("one.txt").exists());
        assert!(to.join("inner").is_dir(), "a folder moves like a file");
        assert_eq!(
            std::fs::read_to_string(to.join("two.txt")).unwrap(),
            "other",
            "the file of the destination is not overwritten"
        );
        assert_eq!(report.done.len(), 2);
        assert_eq!(report.failed.len(), 1);
        assert!(report.failed[0].1.contains("already exists"), "{}", report.failed[0].1);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn folders_are_created_with_their_parents() {
        let root = tree("create");

        let report = create_directories(&[root.join("a/b/c"), root.join("a/b/c"), PathBuf::from("/proc/version/inside")]);

        assert!(root.join("a/b/c").is_dir());
        assert_eq!(report.done.len(), 2, "creating a folder that exists is not an error");
        assert_eq!(report.failed.len(), 1, "a folder inside a file cannot be created");

        let _ = std::fs::remove_dir_all(&root);
    }
}
