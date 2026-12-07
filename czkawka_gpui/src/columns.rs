//! The table columns of each tool, in the order of the tool's string columns.
//!
//! Table column 0 is the selection column; table column `n` shows string column `n - 1` of the
//! row. Sorting uses the same numbering.

use std::path::PathBuf;

use crate::common::StrDataInvalidSymlinks;
use crate::rows::PlainRow;
use crate::tabs::ActiveTab;

/// One table column: the Fluent key of its header, its width in pixels (`None` takes the rest of
/// the table) and whether its text is right-aligned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnSpec {
    pub key: &'static str,
    pub width: Option<f32>,
    pub right_aligned: bool,
}

const fn text(key: &'static str, width: f32) -> ColumnSpec {
    ColumnSpec {
        key,
        width: Some(width),
        right_aligned: false,
    }
}

const fn wide(key: &'static str) -> ColumnSpec {
    ColumnSpec {
        key,
        width: None,
        right_aligned: false,
    }
}

/// The thumbnail column of the image tools: a fixed width, no text.
const fn wide_thumb() -> ColumnSpec {
    ColumnSpec {
        key: "column_preview",
        width: Some(64.),
        right_aligned: false,
    }
}

const fn number(key: &'static str, width: f32) -> ColumnSpec {
    ColumnSpec {
        key,
        width: Some(width),
        right_aligned: true,
    }
}

const SIZE_AND_DATE: [ColumnSpec; 2] = [number("column_size", 90.), text("column_modification_date", 170.)];

/// The columns of a tool's table. The tab must be a tool that lists files.
#[must_use]
pub fn columns(tab: ActiveTab) -> Vec<ColumnSpec> {
    let [size, date] = SIZE_AND_DATE;
    let rest: Vec<ColumnSpec> = match tab {
        ActiveTab::DuplicateFiles | ActiveTab::BigFiles | ActiveTab::EmptyFiles | ActiveTab::TemporaryFiles => {
            vec![size, text("column_file_name", 260.), wide("column_path"), date]
        }
        ActiveTab::EmptyFolders => vec![text("column_file_name", 260.), wide("column_path"), date],
        ActiveTab::BrokenFiles => vec![text("column_file_name", 260.), wide("column_path"), text("column_type_of_error", 220.), size, date],
        ActiveTab::BadExtensions => {
            vec![
                text("column_file_name", 260.),
                wide("column_path"),
                text("column_current_extension", 150.),
                text("column_proper_extension_group", 170.),
                text("column_proper_extension", 220.),
            ]
        }
        ActiveTab::BadNames => vec![text("column_file_name", 260.), text("column_new_name", 260.), wide("column_path")],
        ActiveTab::InvalidSymlinks => {
            vec![
                text("column_symlink_name", 220.),
                text("column_symlink_folder", 260.),
                text("column_destination_path", 260.),
                text("column_type_of_error", 220.),
                date,
            ]
        }
        ActiveTab::SimilarImages => vec![
            wide_thumb(),
            text("column_similarity", 110.),
            number("column_size", 90.),
            text("column_dimensions", 110.),
            text("column_file_name", 240.),
            wide("column_path"),
            text("column_modification_date", 170.),
        ],
        ActiveTab::SimilarVideos => vec![
            number("column_size", 90.),
            text("column_file_name", 240.),
            wide("column_path"),
            text("column_dimensions", 110.),
            text("column_duration", 90.),
            text("column_bitrate", 100.),
            text("column_fps", 80.),
            text("column_codec", 100.),
            text("column_modification_date", 170.),
            text("column_preview", 120.),
        ],
        ActiveTab::SimilarMusic => vec![
            number("column_size", 90.),
            text("column_file_name", 240.),
            text("column_title", 200.),
            text("column_artist", 180.),
            text("column_year", 70.),
            text("column_bitrate", 100.),
            text("column_length", 80.),
            text("column_genre", 110.),
            wide("column_path"),
            text("column_modification_date", 170.),
        ],
        ActiveTab::ExifRemover => vec![size, text("column_file_name", 260.), wide("column_path"), text("column_exif_tags", 320.), date],
        ActiveTab::VideoOptimizer => {
            vec![
                size,
                text("column_file_name", 240.),
                wide("column_path"),
                text("column_codec", 100.),
                text("column_dimensions", 110.),
                text("column_new_dimensions", 170.),
                text("column_duration", 90.),
                text("column_bitrate", 100.),
                date,
            ]
        }
        ActiveTab::Settings | ActiveTab::About | ActiveTab::DiskUsage => Vec::new(),
    };
    let mut all = vec![text("column_selection", 64.)];
    all.extend(rest);
    all
}

/// The columns of a tool's table, or `None` for a tab without a table.
#[must_use]
pub fn table_columns(tab: ActiveTab) -> Option<Vec<ColumnSpec>> {
    let specs = columns(tab);
    (specs.len() > 1).then_some(specs)
}

/// The file or folder a row names: its folder column joined with its name column.
#[must_use]
pub fn row_path(tab: ActiveTab, row: &PlainRow) -> Option<PathBuf> {
    let strings = &row.content().0;
    let (name, folder) = match tab {
        ActiveTab::InvalidSymlinks => {
            let name = strings.get(StrDataInvalidSymlinks::SymlinkName as usize)?.as_str();
            let folder = strings.get(StrDataInvalidSymlinks::SymlinkFolder as usize)?.as_str();
            (name, folder)
        }
        _ => (strings.get(tab.get_str_name_idx())?.as_str(), strings.get(tab.get_str_path_idx())?.as_str()),
    };
    if name.is_empty() && folder.is_empty() {
        return None;
    }
    Some(PathBuf::from(folder).join(name))
}

/// How many columns before the text columns, the selection column included.
#[must_use]
pub fn text_offset(tab: ActiveTab) -> usize {
    if tab == ActiveTab::SimilarImages { 2 } else { 1 }
}

/// The table column that sorts by the string column `string_column`, where 1 is the first text column.
#[must_use]
pub fn table_column(tab: ActiveTab, string_column: usize) -> usize {
    string_column + text_offset(tab) - 1
}

/// Whether a table column is the thumbnail column.
#[must_use]
pub fn is_thumbnail_column(tab: ActiveTab, column: usize) -> bool {
    tab == ActiveTab::SimilarImages && column == text_offset(tab) - 1
}

/// The text of a cell, or `None` for the selection column, the thumbnail column or a row
/// without that column.
#[must_use]
pub fn cell_text(row: &PlainRow, column: usize) -> Option<&str> {
    let index = column.checked_sub(1)?;
    row.content().0.get(index).map(String::as_str)
}

/// Like [`cell_text`], for a tab with a thumbnail column before its text.
#[must_use]
pub fn cell_text_in(tab: ActiveTab, row: &PlainRow, column: usize) -> Option<&str> {
    let index = column.checked_sub(text_offset(tab))?;
    row.content().0.get(index).map(String::as_str)
}

/// The translated header of a column.
#[must_use]
pub fn header(spec: ColumnSpec) -> String {
    crate::i18n::LANGUAGE_LOADER.get(spec.key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::{
        MAX_STR_DATA_BAD_EXTENSIONS, MAX_STR_DATA_BAD_NAMES, MAX_STR_DATA_BIG_FILES, MAX_STR_DATA_BROKEN_FILES, MAX_STR_DATA_DUPLICATE_FILES, MAX_STR_DATA_EMPTY_FILES,
        MAX_STR_DATA_EMPTY_FOLDERS, MAX_STR_DATA_EXIF_REMOVER, MAX_STR_DATA_INVALID_SYMLINKS, MAX_STR_DATA_TEMPORARY_FILES, MAX_STR_DATA_VIDEO_OPTIMIZER,
    };

    fn strings(count: usize) -> PlainRow {
        let content = (0..count).map(|index| format!("value-{index}")).collect();
        PlainRow::item((content, Vec::new()))
    }

    #[test]
    fn every_listed_tool_has_a_table_and_the_others_do_not() {
        for tab in crate::tabs::ALL_TABS {
            let has_table = table_columns(tab).is_some();
            let expected = !matches!(tab, ActiveTab::Settings | ActiveTab::About | ActiveTab::DiskUsage);
            assert_eq!(has_table, expected, "{tab:?}");
        }
    }

    #[test]
    fn the_column_count_is_the_selection_column_plus_the_string_columns() {
        for (tab, string_columns) in [
            (ActiveTab::DuplicateFiles, MAX_STR_DATA_DUPLICATE_FILES),
            (ActiveTab::BigFiles, MAX_STR_DATA_BIG_FILES),
            (ActiveTab::EmptyFiles, MAX_STR_DATA_EMPTY_FILES),
            (ActiveTab::TemporaryFiles, MAX_STR_DATA_TEMPORARY_FILES),
            (ActiveTab::EmptyFolders, MAX_STR_DATA_EMPTY_FOLDERS),
            (ActiveTab::BrokenFiles, MAX_STR_DATA_BROKEN_FILES),
            (ActiveTab::BadExtensions, MAX_STR_DATA_BAD_EXTENSIONS),
            (ActiveTab::BadNames, MAX_STR_DATA_BAD_NAMES),
            (ActiveTab::InvalidSymlinks, MAX_STR_DATA_INVALID_SYMLINKS),
            (ActiveTab::SimilarImages, crate::common::MAX_STR_DATA_SIMILAR_IMAGES),
            (ActiveTab::SimilarVideos, crate::common::MAX_STR_DATA_SIMILAR_VIDEOS),
            (ActiveTab::SimilarMusic, crate::common::MAX_STR_DATA_SIMILAR_MUSIC),
            // The exif table leaves out the two group columns and the video table its preview.
            (ActiveTab::ExifRemover, MAX_STR_DATA_EXIF_REMOVER - 2),
            (ActiveTab::VideoOptimizer, MAX_STR_DATA_VIDEO_OPTIMIZER - 1),
        ] {
            let thumbnails = usize::from(tab == ActiveTab::SimilarImages);
            assert_eq!(columns(tab).len(), string_columns + 1 + thumbnails, "{tab:?}");
        }
    }

    #[test]
    fn every_header_is_translated() {
        for tab in crate::tabs::ALL_TABS {
            for spec in columns(tab) {
                let text = header(spec);
                assert!(!text.is_empty(), "{} of {tab:?} has an empty header", spec.key);
                assert_ne!(text, spec.key, "{} of {tab:?} has no translation", spec.key);
            }
        }
    }

    #[test]
    fn a_cell_shows_the_string_column_before_it() {
        let row = strings(3);
        assert_eq!(cell_text_in(ActiveTab::DuplicateFiles, &row, 0), None, "the selection column holds no text");
        assert_eq!(cell_text_in(ActiveTab::DuplicateFiles, &row, 1), Some("value-0"));
        assert_eq!(cell_text_in(ActiveTab::SimilarImages, &row, 1), None, "the thumbnail column holds no text");
        assert_eq!(cell_text_in(ActiveTab::SimilarImages, &row, 2), Some("value-0"));
        assert!(is_thumbnail_column(ActiveTab::SimilarImages, 1));
        assert!(!is_thumbnail_column(ActiveTab::SimilarImages, 2));
        assert_eq!(
            table_column(ActiveTab::SimilarImages, 1),
            2,
            "the first text column of the image table is its second column after selection"
        );
        assert_eq!(table_column(ActiveTab::DuplicateFiles, 1), 1);
        assert_eq!(cell_text(&row, 0), None, "the selection column holds no text");
        assert_eq!(cell_text(&row, 1), Some("value-0"));
        assert_eq!(cell_text(&row, 3), Some("value-2"));
        assert_eq!(cell_text(&row, 4), None, "a missing column is not a panic");
    }

    #[test]
    fn the_path_of_a_row_is_its_folder_joined_with_its_name() {
        let row = PlainRow::item((vec!["4 KiB".into(), "song.mp3".into(), "/home/user/Music".into(), "date".into()], Vec::new()));
        assert_eq!(row_path(ActiveTab::DuplicateFiles, &row), Some(PathBuf::from("/home/user/Music/song.mp3")));

        let link = PlainRow::item((vec!["link".into(), "/home/user".into(), "/target".into(), "error".into(), "date".into()], Vec::new()));
        assert_eq!(row_path(ActiveTab::InvalidSymlinks, &link), Some(PathBuf::from("/home/user/link")));

        assert_eq!(row_path(ActiveTab::DuplicateFiles, &PlainRow::empty_header()), None, "an empty header names nothing");
    }
}
