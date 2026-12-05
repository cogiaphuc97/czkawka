//! Ordering the result rows: by full name, reversed, or by one column of the active tab.
//!
//! Tabs with groups keep the order of their groups and only reorder the files inside each group.

use crate::common::{SortIdx, connect_i32_into_u64};
use crate::rows::PlainRow;
use crate::tabs::ActiveTab;

/// Direction of a sort.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Ascending,
    Descending,
}

/// Why rows cannot be sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotGrouped(String);

impl std::fmt::Display for NotGrouped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Sorts by `folder/name`, in the tab's name and folder columns.
pub fn sort_by_full_name(rows: Vec<PlainRow>, tab: ActiveTab) -> Result<Vec<PlainRow>, NotGrouped> {
    let name_index = tab.get_str_name_idx();
    let path_index = tab.get_str_path_idx();
    sort_by_key(
        rows,
        tab.get_is_header_mode(),
        |row| {
            let strings = &row.content().0;
            format!("{}/{}", column(strings, path_index), column(strings, name_index))
        },
        false,
    )
}

/// Reverses the rows; in tabs with groups the files inside each group.
pub fn reverse(rows: Vec<PlainRow>, tab: ActiveTab) -> Result<Vec<PlainRow>, NotGrouped> {
    if !tab.get_is_header_mode() {
        let mut items = rows;
        items.reverse();
        return Ok(items);
    }
    sort_by_key(rows, true, |_| 0, true)
}

/// Sorts by the column the user clicked. `string_column` counts the string columns as Krokiet's
/// table does: 0 is the selection column, 1 the first text column.
pub fn sort_by_column(rows: Vec<PlainRow>, tab: ActiveTab, string_column: usize, order: Order) -> Result<Vec<PlainRow>, NotGrouped> {
    let descending = order == Order::Descending;
    match tab.get_str_int_sort_idx(string_column as i32) {
        SortIdx::Selection => Ok(sort_by_key(rows, tab.get_is_header_mode(), |row| row.checked != descending, false)?),
        SortIdx::StrIdx(index) => Ok(sort_by_key(
            rows,
            tab.get_is_header_mode(),
            |row| column(&row.content().0, index as usize).to_owned(),
            descending,
        )?),
        SortIdx::IntIdx(index) => Ok(sort_by_key(rows, tab.get_is_header_mode(), |row| integer(&row.content().1, index as usize), descending)?),
        SortIdx::IntIdxPair(first, second) => Ok(sort_by_key(
            rows,
            tab.get_is_header_mode(),
            |row| connect_i32_into_u64(integer(&row.content().1, first as usize), integer(&row.content().1, second as usize)),
            descending,
        )?),
    }
}

/// Puts the checked rows first, or last with `Order::Descending`.
pub fn sort_by_selection(rows: Vec<PlainRow>, tab: ActiveTab, order: Order) -> Result<Vec<PlainRow>, NotGrouped> {
    sort_by_column(rows, tab, 0, order)
}

/// The shared sort: all rows in flat tabs, the files of each group in grouped tabs.
fn sort_by_key<T: Ord>(rows: Vec<PlainRow>, grouped: bool, key: impl Fn(&PlainRow) -> T, reverse: bool) -> Result<Vec<PlainRow>, NotGrouped> {
    if !grouped {
        let mut items = rows;
        items.sort_by_cached_key(|row| key(row));
        if reverse {
            items.reverse();
        }
        return Ok(items);
    }

    let mut groups = group_by_header(rows)?;
    for (_, files) in &mut groups {
        files.sort_by_cached_key(|row| key(row));
        if reverse {
            files.reverse();
        }
    }
    Ok(groups.into_iter().flat_map(|(header, files)| std::iter::once(header).chain(files)).collect())
}

/// Splits rows into `(header, files of the group)`.
fn group_by_header(rows: Vec<PlainRow>) -> Result<Vec<(PlainRow, Vec<PlainRow>)>, NotGrouped> {
    let mut groups: Vec<(PlainRow, Vec<PlainRow>)> = Vec::new();
    let mut current: Option<(PlainRow, Vec<PlainRow>)> = None;
    for row in rows {
        if row.is_header() {
            if let Some((header, files)) = current.take()
                && !files.is_empty()
            {
                groups.push((header, files));
            }
            current = Some((row, Vec::new()));
        } else {
            match current.as_mut() {
                Some((_, files)) => files.push(row),
                None => return Err(NotGrouped("An item row comes before any group header".into())),
            }
        }
    }
    if let Some((header, files)) = current.take()
        && !files.is_empty()
    {
        groups.push((header, files));
    }
    Ok(groups)
}

/// The value of a string column, or an empty string when the row has no such column.
fn column(strings: &[String], index: usize) -> &str {
    strings.get(index).map_or("", String::as_str)
}

/// The value of an integer column; rows without it count as 0.
fn integer(integers: &[i32], index: usize) -> i32 {
    integers.get(index).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, folder: &str, size: u64) -> PlainRow {
        let (high, low) = crate::common::split_u64_into_i32s(size);
        PlainRow::item((vec![name.into(), folder.into()], vec![0, 0, high, low]))
    }

    fn header() -> PlainRow {
        PlainRow::empty_header()
    }

    /// Column order of the duplicates tab: size, name, folder.
    fn duplicates_item(name: &str, folder: &str, size: u64) -> PlainRow {
        let (high, low) = crate::common::split_u64_into_i32s(size);
        PlainRow::item((vec!["".into(), name.into(), folder.into()], vec![0, 0, high, low]))
    }

    fn names(rows: &[PlainRow]) -> Vec<String> {
        rows.iter()
            .map(|row| {
                if row.is_header() {
                    "<header>".to_string()
                } else {
                    row.content().0.iter().find(|value| !value.is_empty()).cloned().unwrap_or_default()
                }
            })
            .collect()
    }

    #[test]
    fn full_name_sorts_flat_rows() {
        let rows = vec![item("b.txt", "/a", 0), item("a.txt", "/b", 0), item("a.txt", "/a", 0)];

        let sorted = sort_by_full_name(rows, ActiveTab::EmptyFolders).unwrap();

        assert_eq!(names(&sorted), ["a.txt", "b.txt", "a.txt"].map(String::from));
    }

    #[test]
    fn reverse_turns_flat_rows_around() {
        let rows = vec![item("one", "/", 0), item("two", "/", 0), item("three", "/", 0)];

        let reversed = reverse(rows, ActiveTab::EmptyFolders).unwrap();

        assert_eq!(names(&reversed), ["three", "two", "one"].map(String::from));
    }

    #[test]
    fn a_grouped_sort_keeps_headers_in_place_and_sorts_inside_each_group() {
        let rows = vec![
            header(),
            duplicates_item("c.bin", "/g", 30),
            duplicates_item("a.bin", "/g", 10),
            header(),
            duplicates_item("z.bin", "/h", 99),
            duplicates_item("y.bin", "/h", 5),
        ];

        let sorted = sort_by_full_name(rows, ActiveTab::DuplicateFiles).unwrap();

        assert_eq!(names(&sorted), ["<header>", "a.bin", "c.bin", "<header>", "y.bin", "z.bin"].map(String::from));
    }

    #[test]
    fn a_size_column_sort_compares_whole_64_bit_sizes() {
        // 5 GiB and 6 GiB differ only in the high half of the split value.
        let rows = vec![
            header(),
            duplicates_item("big", "/g", 6_u64 << 30),
            duplicates_item("small", "/g", 7),
            duplicates_item("medium", "/g", 5_u64 << 30),
        ];

        let ascending = sort_by_column(rows.clone(), ActiveTab::DuplicateFiles, 1, Order::Ascending).unwrap();
        let descending = sort_by_column(rows, ActiveTab::DuplicateFiles, 1, Order::Descending).unwrap();

        assert_eq!(names(&ascending), ["<header>", "small", "medium", "big"].map(String::from));
        assert_eq!(names(&descending), ["<header>", "big", "medium", "small"].map(String::from));
    }

    #[test]
    fn a_string_column_sort_follows_the_order() {
        let rows = vec![item("b", "/", 0), item("c", "/", 0), item("a", "/", 0)];

        let descending = sort_by_column(rows, ActiveTab::EmptyFolders, 1, Order::Descending).unwrap();

        assert_eq!(names(&descending), ["c", "b", "a"].map(String::from));
    }

    #[test]
    fn selection_sort_puts_checked_rows_last_when_descending() {
        let mut checked = item("checked", "/", 0);
        checked.checked = true;
        let rows = vec![item("plain", "/", 0), checked, item("other", "/", 0)];

        let first = sort_by_selection(rows.clone(), ActiveTab::EmptyFolders, Order::Ascending).unwrap();
        let last = sort_by_selection(rows, ActiveTab::EmptyFolders, Order::Descending).unwrap();

        assert_eq!(names(&first), ["plain", "other", "checked"].map(String::from));
        assert_eq!(names(&last), ["checked", "plain", "other"].map(String::from));
    }

    #[test]
    fn items_before_a_header_are_an_error_not_a_crash() {
        let rows = vec![duplicates_item("loose.bin", "/g", 1), header()];

        let result = sort_by_column(rows, ActiveTab::DuplicateFiles, 1, Order::Ascending);

        assert_eq!(result.err().map(|error| error.to_string()), Some("An item row comes before any group header".into()));
    }

    #[test]
    fn a_grouped_reverse_only_turns_the_files_inside_each_group() {
        let rows = vec![
            header(),
            duplicates_item("first", "/g", 1),
            duplicates_item("second", "/g", 2),
            header(),
            duplicates_item("third", "/h", 3),
        ];

        let reversed = reverse(rows, ActiveTab::DuplicateFiles).unwrap();

        assert_eq!(names(&reversed), ["<header>", "second", "first", "<header>", "third"].map(String::from));
    }
}
