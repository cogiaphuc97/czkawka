//! The rules behind the dialogs, without any UI type: how rows are selected, how a filter is
//! read, which files a rename changes and which EXIF tags a row names.

use std::ops::Range;

use crate::columns::{self, ColumnSpec};
use crate::common::connect_i32_into_u64;
use crate::rows::PlainRow;
use crate::tabs::ActiveTab;

/// A rule of the Select dialog with the Fluent key of its button: what it compares the rows by
/// and whether the row with the highest or the lowest value is the one meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    All,
    None,
    Invert,
    Highest(Measure),
    Lowest(Measure),
    AllButHighest(Measure),
    AllButLowest(Measure),
}

/// What a selection rule compares the rows by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    Size,
    Date,
    PathLength,
}

/// Every rule in the order of the dialog.
#[must_use]
pub fn rules() -> [Rule; 15] {
    [
        Rule::All,
        Rule::None,
        Rule::Invert,
        Rule::Highest(Measure::Size),
        Rule::Lowest(Measure::Size),
        Rule::Highest(Measure::Date),
        Rule::Lowest(Measure::Date),
        Rule::Highest(Measure::PathLength),
        Rule::Lowest(Measure::PathLength),
        Rule::AllButHighest(Measure::Size),
        Rule::AllButLowest(Measure::Size),
        Rule::AllButHighest(Measure::Date),
        Rule::AllButLowest(Measure::Date),
        Rule::AllButHighest(Measure::PathLength),
        Rule::AllButLowest(Measure::PathLength),
    ]
}

impl Rule {
    /// The Fluent key of the rule's button.
    #[must_use]
    pub fn title_key(self) -> &'static str {
        match self {
            Self::All => "selection_all",
            Self::None => "selection_deselect_all",
            Self::Invert => "selection_invert_selection",
            Self::Highest(Measure::Size) => "selection_the_biggest_size",
            Self::Lowest(Measure::Size) => "selection_the_smallest_size",
            Self::Highest(Measure::Date) => "selection_newest",
            Self::Lowest(Measure::Date) => "selection_oldest",
            Self::Highest(Measure::PathLength) => "selection_longest_path",
            Self::Lowest(Measure::PathLength) => "selection_shortest_path",
            Self::AllButHighest(Measure::Size) => "selection_all_except_biggest_size",
            Self::AllButLowest(Measure::Size) => "selection_all_except_smallest_size",
            Self::AllButHighest(Measure::Date) => "selection_all_except_newest",
            Self::AllButLowest(Measure::Date) => "selection_all_except_oldest",
            Self::AllButHighest(Measure::PathLength) => "selection_all_except_longest_path",
            Self::AllButLowest(Measure::PathLength) => "selection_all_except_shortest_path",
        }
    }

    /// Runs the rule. Returns how many rows are ticked.
    pub fn apply(self, rows: &mut [PlainRow]) -> usize {
        let (measure, smallest, except) = match self {
            Self::All => {
                select_all(rows, true);
                return rows.iter().filter(|row| row.checked).count();
            }
            Self::None => {
                select_all(rows, false);
                return 0;
            }
            Self::Invert => return invert(rows),
            Self::Highest(measure) => (measure, false, false),
            Self::Lowest(measure) => (measure, true, false),
            Self::AllButHighest(measure) => (measure, false, true),
            Self::AllButLowest(measure) => (measure, true, true),
        };
        select_extreme(rows, measure, smallest, except)
    }
}

impl Measure {
    /// The value of a row, or `None` for a header or a row without the value. Sizes and dates
    /// are stored as two integers each, the date first and the size after it.
    fn value(self, tab: ActiveTab, row: &PlainRow) -> Option<u64> {
        if row.is_header() {
            return None;
        }
        let integers = &row.content().1;
        match self {
            Self::Size => pair(integers, 2),
            Self::Date => pair(integers, 0),
            Self::PathLength => Some(columns::row_path(tab, row).map_or(0, |path| path.as_os_str().len() as u64)),
        }
    }
}

fn pair(integers: &[i32], from: usize) -> Option<u64> {
    integers.get(from).zip(integers.get(from + 1)).map(|(one, two)| connect_i32_into_u64(*one, *two))
}

/// Checks every row, or none.
pub fn select_all(rows: &mut [PlainRow], checked: bool) {
    for row in rows {
        if !row.is_header() {
            row.checked = checked;
        }
    }
}

/// Turns every tick into a clear and the other way round. Returns how many rows are ticked.
pub fn invert(rows: &mut [PlainRow]) -> usize {
    let mut checked = 0;
    for row in rows {
        if !row.is_header() {
            row.checked = !row.checked;
            checked += usize::from(row.checked);
        }
    }
    checked
}

/// The ranges of item rows of one group. Rows before the first header form a group of their own.
fn groups(rows: &[PlainRow]) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for (index, row) in rows.iter().enumerate() {
        if row.is_header() {
            if start < index {
                ranges.push(start..index);
            }
            start = index + 1;
        }
    }
    if start < rows.len() {
        ranges.push(start..rows.len());
    }
    ranges
}

/// In every group, ticks the row with the highest (or lowest) value, or every other row.
/// Returns how many rows are ticked. Rows without the value are never the extreme.
pub fn select_extreme(rows: &mut [PlainRow], measure: Measure, smallest: bool, except: bool) -> usize {
    let mut checked = 0;
    for range in groups(rows) {
        let group = rows.get_mut(range).unwrap_or_default();
        let extreme = group
            .iter()
            .enumerate()
            .filter_map(|(offset, row)| measure.value(ActiveTab::DuplicateFiles, row).map(|value| (offset, value)))
            .reduce(|best, next| {
                let better = if smallest { next.1 < best.1 } else { next.1 > best.1 };
                if better { next } else { best }
            });
        for (offset, row) in group.iter_mut().enumerate() {
            if row.is_header() {
                continue;
            }
            let is_extreme = extreme.is_some_and(|(index, _)| index == offset);
            row.checked = if except { !is_extreme } else { is_extreme };
            checked += usize::from(row.checked);
        }
    }
    checked
}

/// How a numeric filter compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmp {
    AtLeast,
    AtMost,
    More,
    Less,
    Equal,
}

/// What a filter asks of a cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pattern {
    /// Wildcards: `*` for any text, `?` for one character.
    Text(String),
    Number(Cmp, u64),
}

/// A filter over the rows: a text column by its number counting from 1 (`None` asks every text
/// column) and what its cell has to satisfy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    pub column: Option<usize>,
    pub pattern: Pattern,
}

/// Whether `text` matches a pattern with `*` and `?`. A pattern without an upper-case letter
/// matches either case.
#[must_use]
pub fn wildcard(pattern: &str, text: &str) -> bool {
    let sensitive = pattern.chars().any(char::is_uppercase);
    let (pattern, text): (Vec<char>, Vec<char>) = if sensitive {
        (pattern.chars().collect(), text.chars().collect())
    } else {
        (pattern.to_lowercase().chars().collect(), text.to_lowercase().chars().collect())
    };
    matches(&pattern, &text)
}

/// The matching itself: a `*` takes any part of the text, so every place it could end is tried.
fn matches(pattern: &[char], text: &[char]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some(('*', rest)) => (0..=text.len()).any(|skip| text.get(skip..).is_some_and(|left| matches(rest, left))),
        Some(('?', rest)) => text.split_first().is_some_and(|(_, left)| matches(rest, left)),
        Some((wanted, rest)) => text.split_first().is_some_and(|(have, left)| have == wanted && matches(rest, left)),
    }
}

/// The first number of a cell, so `4 KiB` is 4 and `1920x1080` is 1920.
#[must_use]
pub fn number(text: &str) -> Option<u64> {
    let digits: String = text.trim_start().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// Reads `<column>: <pattern>`, like `name: *.png` or `size: >= 2048`. The column is its number
/// counting from 1, or a part of its header. Without a column every text column is asked.
pub fn parse_filter(tab: ActiveTab, text: &str) -> Result<Filter, String> {
    let text = text.trim();
    let Some((head, body)) = text.split_once(':') else {
        return Ok(Filter {
            column: None,
            pattern: parse_pattern(text),
        });
    };
    let wanted = head.trim().to_lowercase();
    let specs: Vec<ColumnSpec> = columns::columns(tab).into_iter().skip(columns::text_offset(tab)).collect();
    let column = match wanted.parse::<usize>() {
        Ok(number) if number >= 1 && number <= specs.len() => Some(number - 1),
        _ => specs
            .iter()
            .position(|spec| columns::header(*spec).to_lowercase().contains(&wanted))
            .map(Some)
            .ok_or_else(|| format!("{}: {wanted}", crate::i18n::LANGUAGE_LOADER.get("popup_custom_column_name_header_text")))?,
    };
    Ok(Filter {
        column,
        pattern: parse_pattern(body.trim()),
    })
}

pub(super) fn parse_pattern(text: &str) -> Pattern {
    let operator = [(">=", Cmp::AtLeast), ("<=", Cmp::AtMost), (">", Cmp::More), ("<", Cmp::Less), ("=", Cmp::Equal)]
        .into_iter()
        .find(|(sign, _)| text.starts_with(sign));
    match operator.and_then(|(sign, cmp)| text.strip_prefix(sign).and_then(number).map(|value| Pattern::Number(cmp, value))) {
        Some(pattern) => pattern,
        None => Pattern::Text(text.to_string()),
    }
}

impl Filter {
    /// Whether a cell satisfies the pattern.
    #[must_use]
    pub fn matches(&self, cell: &str) -> bool {
        match &self.pattern {
            Pattern::Text(pattern) => wildcard(pattern, cell),
            Pattern::Number(cmp, value) => number(cell).is_some_and(|found| match cmp {
                Cmp::AtLeast => found >= *value,
                Cmp::AtMost => found <= *value,
                Cmp::More => found > *value,
                Cmp::Less => found < *value,
                Cmp::Equal => found == *value,
            }),
        }
    }

    /// Ticks (or clears) every row with a matching cell. Returns how many rows match.
    pub fn apply(&self, tab: ActiveTab, rows: &mut [PlainRow], checked: bool) -> usize {
        let count = columns::columns(tab).len() - columns::text_offset(tab);
        let mut matched = 0;
        for row in rows {
            if row.is_header() {
                continue;
            }
            let cells: Vec<&str> = (0..count).filter_map(|index| row.content().0.get(index).map(String::as_str)).collect();
            let hits = match self.column {
                Some(column) => cells.get(column).is_some_and(|cell| self.matches(cell)),
                None => cells.iter().any(|cell| self.matches(cell)),
            };
            if hits {
                row.checked = checked;
                matched += 1;
            }
        }
        matched
    }
}

/// The renames of the ticked rows of the two renaming tools: the new name column of Bad Names,
/// the proper extension column of Bad Extensions. Rows without a change are left out.
#[must_use]
pub fn renames(tab: ActiveTab, rows: &[PlainRow]) -> Vec<(std::path::PathBuf, std::path::PathBuf)> {
    let (name_column, new_column) = match tab {
        ActiveTab::BadNames => (0, 1),
        ActiveTab::BadExtensions => (0, 4),
        _ => return Vec::new(),
    };
    rows.iter()
        .filter(|row| row.checked && !row.is_header())
        .filter_map(|row| {
            let strings = &row.content().0;
            let path = columns::row_path(tab, row)?;
            let new = strings.get(new_column)?.as_str();
            let name = strings.get(name_column).map(String::as_str)?;
            let target = if tab == ActiveTab::BadNames {
                path.with_file_name(new)
            } else {
                path.with_extension(new)
            };
            (new != name && !new.is_empty() && target != path).then_some((path, target))
        })
        .collect()
}

/// The EXIF tags a row of the exif tool names, as the cleaner takes them: the number of each
/// tag with its group, from the two columns of the row like `270, 271` and `IFD0, Exif`.
#[must_use]
pub fn exif_tags(row: &PlainRow) -> Vec<(u16, String)> {
    let strings = &row.content().0;
    let Some(codes) = strings.get(6) else {
        return Vec::new();
    };
    let groups: Vec<&str> = strings.get(5).map(|groups| groups.split(',').map(str::trim).collect()).unwrap_or_default();
    codes
        .split(',')
        .filter_map(|code| code.trim().parse::<u16>().ok())
        .enumerate()
        .map(|(index, code)| (code, groups.get(index).copied().unwrap_or_default().to_string()))
        .collect()
}
