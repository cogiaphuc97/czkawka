//! The rules of the dialogs on sample rows: selection, filters, the rename plan and EXIF tags.

#![allow(clippy::indexing_slicing, reason = "tests read rows by position")]

use super::rules::*;
use crate::rows::PlainRow;
use crate::tabs::ActiveTab;

fn file(name: &str, folder: &str, size: u64, date: u64) -> PlainRow {
    let (date_parts, size_parts) = (crate::common::split_u64_into_i32s(date), crate::common::split_u64_into_i32s(size));
    PlainRow::item((
        vec![format!("{size} KiB"), name.into(), folder.into(), "date".into()],
        vec![date_parts.0, date_parts.1, size_parts.0, size_parts.1],
    ))
}

fn duplicates() -> Vec<PlainRow> {
    vec![
        PlainRow::empty_header(),
        file("a.mp4", "/m", 10, 2020),
        file("b.mp4", "/m/long/folder", 30, 2021),
        file("c.mp4", "/m", 20, 2022),
        PlainRow::empty_header(),
        file("x.mp4", "/m", 5, 1999),
        file("y.mp4", "/m", 7, 2000),
    ]
}

fn checked(rows: &[PlainRow]) -> Vec<bool> {
    rows.iter().map(|row| row.checked).collect()
}

#[test]
fn select_all_and_invert_skip_the_headers() {
    let mut rows = duplicates();

    select_all(&mut rows, true);
    assert_eq!(checked(&rows), [false, true, true, true, false, true, true]);

    assert_eq!(invert(&mut rows), 0, "everything was ticked, so nothing is");
    assert_eq!(invert(&mut rows), 5);
    assert_eq!(checked(&rows), [false, true, true, true, false, true, true], "two inversions tick everything again");
}

#[test]
fn the_extreme_is_found_in_every_group_and_the_other_way_round() {
    let mut rows = duplicates();

    assert_eq!(select_extreme(&mut rows, Measure::Size, false, false), 2);
    assert_eq!(checked(&rows), [false, false, true, false, false, false, true], "the biggest file of each group");

    assert_eq!(select_extreme(&mut rows, Measure::Date, true, true), 3);
    assert_eq!(checked(&rows), [false, false, true, true, false, false, true], "all but the oldest of each group");

    assert_eq!(select_extreme(&mut rows, Measure::PathLength, false, false), 2, "the longest path of each group");
    assert!(
        rows[2].checked && rows[5].checked && !rows[6].checked,
        "the longest path of each group; of two equally long the first: {:?} {:?}",
        checked(&rows),
        rows.iter()
            .map(|row| crate::columns::row_path(ActiveTab::DuplicateFiles, row).map(|p| p.display().to_string()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn every_rule_is_translated_and_runs() {
    let mut rows = duplicates();
    assert_eq!(rules().len(), 15);

    for rule in rules() {
        assert_ne!(crate::i18n::LANGUAGE_LOADER.get(rule.title_key()), rule.title_key(), "{rule:?}");
        rows[0].checked = false;
        let count = rule.apply(&mut rows);
        assert_eq!(count, rows.iter().filter(|row| row.checked).count(), "{rule:?} counts the ticked rows");
        assert!(!rows[0].checked && !rows[4].checked, "{rule:?} leaves the headers alone");
    }

    Rule::All.apply(&mut rows);
    assert_eq!(checked(&rows), [false, true, true, true, false, true, true]);
    assert_eq!(Rule::None.apply(&mut rows), 0);
    assert_eq!(Rule::Invert.apply(&mut rows), 5, "nothing was ticked, so everything is");
}

#[test]
fn rows_before_a_header_form_their_own_group_and_nothing_is_no_crash() {
    let mut rows = vec![file("loose", "/m", 1, 1), PlainRow::empty_header(), file("in", "/m", 2, 1)];

    select_extreme(&mut rows, Measure::Size, false, false);

    assert_eq!(checked(&rows), [true, false, true]);

    let mut empty: Vec<PlainRow> = Vec::new();
    assert_eq!(select_extreme(&mut empty, Measure::Size, false, false), 0);
    assert_eq!(invert(&mut empty), 0);
    assert_eq!(Rule::All.apply(&mut empty), 0);
}

#[test]
fn wildcards_match_any_text_and_one_character() {
    assert!(wildcard("*.rs", "/home/user/main.rs"));
    assert!(wildcard("*/user/*", "/home/user/main.rs"));
    assert!(wildcard("main.?s", "main.rs"));
    assert!(wildcard("", ""));
    assert!(wildcard("*", "anything"));
    assert!(!wildcard("", "text"));
    assert!(!wildcard("*.rs", "main.txt"));
    assert!(!wildcard("a*b*c", "acb"), "the letters after the stars have to follow");
    assert!(wildcard("a*b*c", "aXbYc"));
    assert!(!wildcard("MAIN.RS", "main.rs"), "an upper-case pattern keeps its case");
    assert!(wildcard("MAIN.RS", "MAIN.RS"));
    assert!(wildcard("main.rs", "MAIN.RS"), "a lower-case pattern matches either case");
}

#[test]
fn a_filter_reads_the_column_and_the_pattern() {
    let filter = parse_filter(ActiveTab::DuplicateFiles, "name: *.mp4").unwrap();
    assert_eq!(filter.column, Some(1), "size is the first column, the name the second");
    assert!(filter.matches("a.mp4") && !filter.matches("a.txt"));

    let filter = parse_filter(ActiveTab::DuplicateFiles, "1: >= 20").unwrap();
    assert_eq!(filter.pattern, Pattern::Number(Cmp::AtLeast, 20));
    assert!(filter.matches("30 KiB") && !filter.matches("4 KiB"));

    let filter = parse_filter(ActiveTab::DuplicateFiles, "/m/*").unwrap();
    assert_eq!(filter.column, None, "without a column every text column is asked");

    let error = parse_filter(ActiveTab::DuplicateFiles, "nothing-here: x").unwrap_err();
    assert!(error.contains("nothing-here"), "{error}");

    assert_eq!(parse_pattern("< 5"), Pattern::Number(Cmp::Less, 5));
    assert_eq!(parse_pattern("= 0"), Pattern::Number(Cmp::Equal, 0));
    assert_eq!(parse_pattern("<= 5"), Pattern::Number(Cmp::AtMost, 5));
    assert_eq!(parse_pattern("> text"), Pattern::Text("> text".into()), "no number, so text");
}

#[test]
fn a_filter_ticks_the_matching_rows() {
    let mut rows = duplicates();

    let filter = parse_filter(ActiveTab::DuplicateFiles, "path: */long/*").unwrap();
    assert_eq!(filter.apply(ActiveTab::DuplicateFiles, &mut rows, true), 1);
    assert_eq!(checked(&rows), [false, false, true, false, false, false, false]);

    let filter = parse_filter(ActiveTab::DuplicateFiles, "size: < 8").unwrap();
    assert_eq!(filter.apply(ActiveTab::DuplicateFiles, &mut rows, true), 2);
    assert_eq!(checked(&rows), [false, false, true, false, false, true, true]);
    assert_eq!(filter.apply(ActiveTab::DuplicateFiles, &mut rows, false), 2, "the same filter clears the rows");
    assert_eq!(checked(&rows), [false, false, true, false, false, false, false]);

    let filter = parse_filter(ActiveTab::DuplicateFiles, "*b.mp4").unwrap();
    assert_eq!(filter.apply(ActiveTab::DuplicateFiles, &mut rows, true), 1, "every text column is asked");
    assert!(rows[2].checked);
}

#[test]
fn the_rename_plan_follows_the_tool() {
    let mut names = vec![
        PlainRow::item((vec!["a:b.txt".into(), "a_b.txt".into(), "/m".into()], vec![])),
        PlainRow::item((vec!["fine.txt".into(), "fine.txt".into(), "/m".into()], vec![])),
    ];
    select_all(&mut names, true);

    assert_eq!(
        renames(ActiveTab::BadNames, &names),
        [(std::path::PathBuf::from("/m/a:b.txt"), std::path::PathBuf::from("/m/a_b.txt"))],
        "a row whose new name is its old name is left out"
    );

    let mut extensions = vec![PlainRow::item((vec!["photo.txt".into(), "/m".into(), "txt".into(), "images".into(), "jpg".into()], vec![]))];
    select_all(&mut extensions, true);

    let plan = renames(ActiveTab::BadExtensions, &extensions);
    assert_eq!(plan.len(), 1);
    assert!(plan[0].1.ends_with("photo.jpg"), "{}", plan[0].1.display());
    assert!(renames(ActiveTab::DuplicateFiles, &names).is_empty(), "the other tools rename nothing");
}

#[test]
fn the_exif_tags_of_a_row_are_its_code_column() {
    let row = PlainRow::item((
        vec![
            "1 KiB".into(),
            "a.jpg".into(),
            "/m".into(),
            "2 (a, b)".into(),
            "date".into(),
            "Exif,IFD1".into(),
            "271, 274".into(),
        ],
        vec![],
    ));
    assert_eq!(
        exif_tags(&row),
        [(271, "Exif".to_string()), (274, "IFD1".to_string())],
        "each number goes with the group next to it"
    );
    assert!(exif_tags(&PlainRow::empty_header()).is_empty());
}
