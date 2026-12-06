//! Running the disk usage scan on a worker thread.

use crate::disk_usage::chart::Chart;
use crate::scan::ScanData;
use crate::tabs::ActiveTab;

/// Runs the scan of the disk usage tool. The outcome carries the chart instead of rows.
pub fn run(sd: &ScanData) -> crate::scan::ScanOutcome {
    let empty = |critical| crate::scan::ScanOutcome {
        tab: ActiveTab::DiskUsage,
        rows: Vec::new(),
        critical,
        messages: String::new(),
        summary: String::new(),
        stopped: false,
        items_found: 0,
        groups: 0,
        chart: None,
    };
    let chart = match Chart::scan(sd) {
        Ok(chart) => chart,
        Err(error) => return empty(Some(error)),
    };
    let summary = humansize::format_size(chart.total_size(), humansize::BINARY);
    crate::scan::ScanOutcome {
        summary,
        chart: Some(Box::new(chart)),
        ..empty(None)
    }
}

/// Runs the scan on a worker thread and returns where its outcome will arrive.
pub fn spawn(sd: ScanData) -> crossbeam_channel::Receiver<crate::scan::ScanOutcome> {
    let (sender, receiver) = crossbeam_channel::bounded(1);
    std::thread::Builder::new()
        .stack_size(czkawka_core::common::consts::DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let _ = sender.send(run(&sd));
        })
        .expect("A scan thread could not be started, so nothing can be searched");
    receiver
}
