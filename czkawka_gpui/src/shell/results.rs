//! What a finished scan shows in a tool's table, and which of its rows the user ticked.
//! It holds no UI types, so its rules are tested without a window.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::RwLock;

use crate::columns::row_path;
use crate::rows::PlainRow;
use crate::scan::ScanOutcome;
use crate::sort::{NotGrouped, Order, sort_by_column};
use crate::tabs::ActiveTab;

/// The rows a table draws. The table delegate and the view share them.
pub type SharedRows = Rc<RwLock<Vec<PlainRow>>>;

/// The result of the last scan of one tool.
#[derive(Debug, Default)]
pub struct Results {
    pub rows: SharedRows,
    /// One sentence with the outcome, already translated.
    pub summary: String,
    /// What the user last asked for and got back: a removal report or a failed sort.
    pub notice: String,
    pub stopped: bool,
}

/// The index of a row in the table.
type RowIndex = usize;

impl Results {
    /// The state after a scan: its rows in scan order, nothing ticked.
    #[must_use]
    pub fn from_outcome(outcome: &ScanOutcome) -> Self {
        Self {
            rows: Rc::new(RwLock::new(outcome.rows.clone())),
            summary: outcome.summary.clone(),
            notice: String::new(),
            stopped: outcome.stopped,
        }
    }

    /// Results that show existing rows, used to sort them in place.
    #[must_use]
    pub fn with_rows(rows: SharedRows) -> Self {
        Self {
            rows,
            summary: String::new(),
            notice: String::new(),
            stopped: false,
        }
    }

    fn read<T>(&self, read: impl FnOnce(&[PlainRow]) -> T) -> T {
        let rows = self.rows.read().unwrap_or_else(|poisoned| poisoned.into_inner());
        read(&rows)
    }

    fn edit(&self, edit: impl FnOnce(&mut Vec<PlainRow>)) {
        let mut rows = self.rows.write().unwrap_or_else(|poisoned| poisoned.into_inner());
        edit(&mut rows);
    }

    /// Whether the row is ticked; a row that does not exist is not.
    #[must_use]
    pub fn is_checked(&self, index: RowIndex) -> bool {
        self.read(|rows| rows.get(index).is_some_and(|row| row.checked))
    }

    /// Ticks or clears one row. A header stands for its whole group: its files follow it.
    pub fn set_checked(&self, index: RowIndex, checked: bool) {
        self.edit(|rows| {
            let group_end = group_end(rows, index);
            if let Some(row) = rows.get_mut(index) {
                row.checked = checked;
                if let Some(files) = rows.get_mut(index + 1..group_end) {
                    for file in files {
                        file.checked = checked;
                    }
                }
            }
        });
    }

    /// Ticks or clears every row.
    pub fn set_all(&self, checked: bool) {
        self.edit(|rows| {
            for row in rows.iter_mut() {
                row.checked = checked;
            }
        });
    }

    /// The files and folders of the ticked rows, in table order and without repeats.
    #[must_use]
    pub fn checked_paths(&self, tab: ActiveTab) -> Vec<PathBuf> {
        self.read(|rows| {
            rows.iter()
                .filter(|row| row.checked && !row.is_header())
                .filter_map(|row| row_path(tab, row))
                .fold(Vec::new(), |mut paths, path| {
                    if !paths.contains(&path) {
                        paths.push(path);
                    }
                    paths
                })
        })
    }

    /// How many rows are ticked.
    #[must_use]
    pub fn checked_count(&self) -> usize {
        self.read(|rows| rows.iter().filter(|row| row.checked && !row.is_header()).count())
    }

    /// Sorts the rows by one table column; column 0 is the selection column.
    pub fn sort(&self, tab: ActiveTab, column: usize, order: Order) -> Result<(), NotGrouped> {
        let mut rows = self.read(<[PlainRow]>::to_vec);
        rows = sort_by_column(rows, tab, column, order)?;
        self.edit(|current| *current = rows);
        Ok(())
    }

    /// Forgets the rows that name a removed path, and clears the ticks of the rows that stay.
    pub fn forget(&self, tab: ActiveTab, removed: &[PathBuf]) {
        self.edit(|rows| {
            rows.retain(|row| row.is_header() || !row_path(tab, row).is_some_and(|path| removed.contains(&path)));
            for row in rows.iter_mut() {
                row.checked = false;
            }
        });
    }
}

/// The index just past the group that starts at a header, or `index + 1` for a file row.
fn group_end(rows: &[PlainRow], index: usize) -> usize {
    if !rows.get(index).is_some_and(PlainRow::is_header) {
        return index + 1;
    }
    (index + 1..rows.len()).find(|next| rows.get(*next).is_some_and(PlainRow::is_header)).unwrap_or(rows.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: u64 = 10;

    fn file(name: &str, folder: &str) -> PlainRow {
        PlainRow::item((
            vec![format!("{SIZE} B"), name.into(), folder.into(), "2026-01-01 00:00:00".into()],
            vec![0, 0, 0, SIZE as i32],
        ))
    }

    fn duplicate_outcome() -> ScanOutcome {
        let rows = vec![
            PlainRow::empty_header(),
            file("a.bin", "/one"),
            file("a.bin", "/two"),
            PlainRow::empty_header(),
            file("b.bin", "/one"),
            file("b.bin", "/two"),
            file("b.bin", "/three"),
        ];
        ScanOutcome {
            tab: ActiveTab::DuplicateFiles,
            rows,
            critical: None,
            messages: String::new(),
            summary: "Found 5 files in 2 groups".into(),
            stopped: false,
            items_found: 5,
            groups: 2,
            chart: None,
        }
    }

    fn paths(results: &Results) -> Vec<String> {
        results
            .checked_paths(ActiveTab::DuplicateFiles)
            .iter()
            .map(|path| path.to_string_lossy().to_string())
            .collect()
    }

    #[test]
    fn an_outcome_becomes_unticked_rows_with_its_summary() {
        let results = Results::from_outcome(&duplicate_outcome());

        assert_eq!(results.read(<[PlainRow]>::len), 7);
        assert_eq!(results.checked_count(), 0);
        assert_eq!(results.summary, "Found 5 files in 2 groups");
        assert!(!results.stopped);
    }

    #[test]
    fn a_stopped_scan_is_shown_as_stopped() {
        let mut outcome = duplicate_outcome();
        outcome.stopped = true;
        outcome.summary = String::new();

        assert!(Results::from_outcome(&outcome).stopped);
        assert_eq!(Results::from_outcome(&outcome).read(<[PlainRow]>::len), 7, "the partial rows are kept");
    }

    #[test]
    fn ticking_a_file_names_only_that_file() {
        let results = Results::from_outcome(&duplicate_outcome());

        results.set_checked(2, true);

        assert_eq!(paths(&results), ["/two/a.bin"]);
        assert_eq!(results.checked_count(), 1);
    }

    #[test]
    fn ticking_a_header_names_every_file_of_its_group() {
        let results = Results::from_outcome(&duplicate_outcome());

        results.set_checked(3, true);

        assert_eq!(paths(&results), ["/one/b.bin", "/two/b.bin", "/three/b.bin"]);
    }

    #[test]
    fn clearing_a_header_clears_its_files() {
        let results = Results::from_outcome(&duplicate_outcome());
        results.set_all(true);

        results.set_checked(0, false);

        assert_eq!(paths(&results), ["/one/b.bin", "/two/b.bin", "/three/b.bin"]);
    }

    #[test]
    fn a_row_that_does_not_exist_changes_nothing() {
        let results = Results::from_outcome(&duplicate_outcome());

        results.set_checked(50, true);

        assert_eq!(results.checked_count(), 0);
        assert!(!results.is_checked(50));
    }

    #[test]
    fn sorting_keeps_the_groups_and_their_ticked_files_together() {
        let results = Results::from_outcome(&duplicate_outcome());
        results.set_checked(5, true);

        results.sort(ActiveTab::DuplicateFiles, 3, Order::Descending).unwrap();

        assert_eq!(paths(&results), ["/two/b.bin"], "the ticked file moved with its sort");
        let folders: Vec<String> = results.read(|rows| rows.iter().filter(|row| !row.is_header()).map(|row| row.content().0[2].clone()).collect());
        assert_eq!(folders, ["/two", "/one", "/two", "/three", "/one"]);
    }

    #[test]
    fn forgetting_removed_rows_drops_them_and_clears_the_other_ticks() {
        let results = Results::from_outcome(&duplicate_outcome());
        results.set_all(true);

        results.forget(ActiveTab::DuplicateFiles, &[PathBuf::from("/two/a.bin"), PathBuf::from("/one/b.bin")]);

        assert_eq!(results.read(<[PlainRow]>::len), 5);
        assert_eq!(results.checked_count(), 0);
    }
}
