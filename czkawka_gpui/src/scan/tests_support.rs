//! Sample scan data for tests of other modules.

use crate::rows::PlainRow;
use crate::scan::ScanOutcome;
use crate::tabs::ActiveTab;

/// The outcome of a duplicate scan with one group of three files.
#[must_use]
pub fn sample_outcome() -> ScanOutcome {
    let file = |folder: &str| PlainRow::item((vec!["1 KiB".into(), "a.bin".into(), folder.into(), "2026-01-01 00:00:00".into()], vec![0, 0, 0, 1024]));
    let rows = vec![PlainRow::empty_header(), file("/one"), file("/two"), file("/three")];
    ScanOutcome {
        tab: ActiveTab::DuplicateFiles,
        rows,
        critical: None,
        messages: String::new(),
        summary: "Found 2 duplicate files in 1 group".into(),
        stopped: false,
        items_found: 2,
        groups: 1,
        chart: None,
    }
}
