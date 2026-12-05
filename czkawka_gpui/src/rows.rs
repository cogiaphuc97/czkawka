//! Result rows shared by every tool, before they are shown in a table.
//!
//! A row is a header (a group with an optional reference entry) or an item. Krokiet keeps the same
//! shape, so row building, sorting and selection port without changes.

use rayon::prelude::*;

/// String columns and integer columns of one row.
pub type RowContent = (Vec<String>, Vec<i32>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlainRow {
    /// `Some(true)` for a header with a reference entry, `Some(false)` for an empty header, `None` for an item.
    filled_header_row: Option<bool>,
    content: RowContent,
    /// Whether the user ticked this row.
    pub checked: bool,
    /// Whether the row is the one the keyboard works on.
    pub focused_row: bool,
}

impl PlainRow {
    #[must_use]
    pub fn item(content: RowContent) -> Self {
        Self {
            filled_header_row: None,
            content,
            checked: false,
            focused_row: false,
        }
    }

    #[must_use]
    pub fn header(content: RowContent) -> Self {
        Self {
            filled_header_row: Some(true),
            content,
            checked: false,
            focused_row: false,
        }
    }

    #[must_use]
    pub fn empty_header() -> Self {
        Self {
            filled_header_row: Some(false),
            content: (Vec::new(), Vec::new()),
            checked: false,
            focused_row: false,
        }
    }

    /// Whether the row is a header.
    #[must_use]
    pub fn is_header(&self) -> bool {
        self.filled_header_row.is_some()
    }

    /// Whether the header shows a reference entry.
    #[must_use]
    pub fn is_filled_header(&self) -> bool {
        self.filled_header_row.unwrap_or(false)
    }

    #[must_use]
    pub fn content(&self) -> &RowContent {
        &self.content
    }
}

/// Builds one item row per entry, in the order of the entries.
pub fn flat_rows<T: Send>(entries: Vec<T>, prepare: impl Fn(T) -> RowContent + Sync + Send) -> Vec<PlainRow> {
    entries.into_par_iter().map(|entry| PlainRow::item(prepare(entry))).collect()
}

/// Builds a header row followed by the item rows of every group.
pub fn grouped_rows<T: Send>(groups: Vec<(Option<T>, Vec<T>)>, prepare: impl Fn(T) -> RowContent + Sync + Send) -> Vec<PlainRow> {
    let group_rows = |(reference, entries): (Option<T>, Vec<T>)| {
        let header = match reference {
            Some(reference) => PlainRow::header(prepare(reference)),
            None => PlainRow::empty_header(),
        };
        std::iter::once(header)
            .chain(entries.into_iter().map(|entry| PlainRow::item(prepare(entry))))
            .collect::<Vec<_>>()
    };
    groups.into_par_iter().flat_map_iter(group_rows).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content(name: &str, value: i32) -> RowContent {
        (vec![name.into()], vec![value])
    }

    fn prepare(entry: (&'static str, i32)) -> RowContent {
        content(entry.0, entry.1)
    }

    #[test]
    fn flat_rows_keep_order_for_large_input() {
        let entries: Vec<(&str, i32)> = (0..10_000).map(|i| ("a", i)).collect();
        let rows = flat_rows(entries, prepare);
        let expected: Vec<PlainRow> = (0..10_000).map(|i| PlainRow::item(content("a", i))).collect();
        assert_eq!(rows, expected);
    }

    #[test]
    fn grouped_rows_put_header_before_each_group() {
        let groups = vec![(Some(("ref", 1)), vec![("a", 2), ("b", 3)]), (None, vec![("c", 4)])];
        let rows = grouped_rows(groups, prepare);
        let expected = vec![
            PlainRow::header(content("ref", 1)),
            PlainRow::item(content("a", 2)),
            PlainRow::item(content("b", 3)),
            PlainRow::empty_header(),
            PlainRow::item(content("c", 4)),
        ];
        assert_eq!(rows, expected);
    }

    #[test]
    fn header_flags_match_the_row_kind() {
        assert!(PlainRow::header(content("ref", 1)).is_header());
        assert!(PlainRow::header(content("ref", 1)).is_filled_header());
        assert!(PlainRow::empty_header().is_header());
        assert!(!PlainRow::empty_header().is_filled_header());
        assert!(!PlainRow::item(content("a", 2)).is_header());
    }
}
