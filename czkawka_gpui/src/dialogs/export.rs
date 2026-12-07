//! Writing the rows of a table as CSV. The core writes the JSON and text files of a result
//! through `PrintResults`; it has no CSV writer, so the table is written here.

use crate::columns;
use crate::rows::PlainRow;
use crate::tabs::ActiveTab;

/// One cell of CSV: a cell with a comma, a quote or a line break is quoted, and a quote inside
/// it is written twice.
#[must_use]
pub fn cell(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

/// The rows as CSV: a header line with the column names, then one line per file. The header
/// rows of groups are left out, the selection column is not written.
#[must_use]
pub fn csv(tab: ActiveTab, rows: &[PlainRow]) -> String {
    let offset = columns::text_offset(tab);
    let mut lines = vec![
        columns::columns(tab)
            .into_iter()
            .skip(offset)
            .map(|spec| cell(&columns::header(spec)))
            .collect::<Vec<_>>()
            .join(","),
    ];
    for row in rows.iter().filter(|row| !row.is_header()) {
        let cells: Vec<String> = (0..row.content().0.len())
            .map(|index| cell(row.content().0.get(index).map_or("", String::as_str)))
            .collect();
        lines.push(cells.join(","));
    }
    lines.join("\n") + "\n"
}

/// The name of the CSV file of a tool next to the files the core writes.
#[must_use]
pub fn file_name(tab: ActiveTab) -> Option<&'static str> {
    match tab {
        ActiveTab::DuplicateFiles => Some("results_duplicates.csv"),
        ActiveTab::EmptyFolders => Some("results_empty_directories.csv"),
        ActiveTab::EmptyFiles => Some("results_empty_files.csv"),
        ActiveTab::BigFiles => Some("results_big_files.csv"),
        ActiveTab::TemporaryFiles => Some("results_temporary_files.csv"),
        ActiveTab::InvalidSymlinks => Some("results_invalid_symlinks.csv"),
        ActiveTab::BrokenFiles => Some("results_broken_files.csv"),
        ActiveTab::BadExtensions => Some("results_bad_extensions.csv"),
        ActiveTab::BadNames => Some("results_bad_names.csv"),
        ActiveTab::SimilarImages => Some("results_similar_images.csv"),
        ActiveTab::SimilarVideos => Some("results_similar_videos.csv"),
        ActiveTab::SimilarMusic => Some("results_similar_music.csv"),
        ActiveTab::ExifRemover => Some("results_exif_remover.csv"),
        ActiveTab::VideoOptimizer => Some("results_video_optimizer.csv"),
        ActiveTab::Settings | ActiveTab::About | ActiveTab::DiskUsage => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_with_a_comma_or_a_quote_is_quoted() {
        assert_eq!(cell("plain"), "plain");
        assert_eq!(cell("a,b"), "\"a,b\"");
        assert_eq!(cell("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(cell("two\nlines"), "\"two\nlines\"");
    }

    #[test]
    fn the_rows_are_written_under_their_column_names_without_headers() {
        let rows = vec![
            PlainRow::empty_header(),
            PlainRow::item((vec!["4 KiB".into(), "a,b.txt".into(), "/m".into(), "date".into()], vec![0; 4])),
            PlainRow::item((vec!["8 KiB".into(), "c.txt".into(), "/m".into(), "date".into()], vec![0; 4])),
        ];

        let text = csv(ActiveTab::DuplicateFiles, &rows);

        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert!(
            lines[0].contains(&columns::header(columns::columns(ActiveTab::DuplicateFiles)[1])),
            "the column names are translated: {}",
            lines[0]
        );
        assert_eq!(lines[1], "4 KiB,\"a,b.txt\",/m,date");
        assert_eq!(lines[2], "8 KiB,c.txt,/m,date");
        assert!(text.ends_with('\n'));
    }

    #[test]
    fn every_tool_with_a_table_has_a_file_name() {
        for tab in crate::tabs::ALL_TABS {
            assert_eq!(file_name(tab).is_some(), columns::table_columns(tab).is_some(), "{tab:?}");
        }
    }
}
