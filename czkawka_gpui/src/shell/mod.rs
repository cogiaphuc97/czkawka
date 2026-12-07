//! State of the application shell: the active tab, whether a scan runs, the flag that stops it,
//! and the progress shown. It holds no UI types, so its rules are tested without a window.

use std::sync::Arc;
use std::sync::Mutex as StdMutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::scan::{ScanData, ScanHandle, ScanOutcome, supports};
use crate::settings::model::SettingsCustom;
use crate::shared_models::SharedModels;
use crate::tabs::ActiveTab;

/// What the progress bar shows while a scan runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    pub current: u64,
    pub total: u64,
    pub step_name: String,
}

impl Progress {
    /// The finished share, from 0 to 1. Zero while nothing is known.
    #[must_use]
    pub fn fraction(&self) -> f32 {
        if self.total == 0 { 0.0 } else { (self.current as f32 / self.total as f32).min(1.0) }
    }
}

/// What a tool view needs beside its tab: the settings and the tools of the last scans.
#[derive(Clone)]
pub struct ToolContext {
    pub settings: SettingsCustom,
    pub shared_models: Arc<StdMutex<SharedModels>>,
}

pub struct Shell {
    pub active_tab: ActiveTab,
    pub settings: SettingsCustom,
    /// Whether a scan is running; a started scan also reports this through its progress.
    pub scanning: bool,
    /// The flag the running scan polls. Replaced by every `start_scan`.
    pub stop_flag: Arc<AtomicBool>,
    pub progress: Progress,
    /// The tools of the last scans, kept for actions on their results.
    pub shared_models: Arc<StdMutex<SharedModels>>,
}

/// What a poll of a running scan found.
#[derive(Debug)]
pub enum ScanPoll {
    /// The scan still runs; the progress was updated.
    Running,
    /// The scan ended and hands back what it found, complete or stopped.
    Finished(Box<ScanOutcome>),
    /// The worker thread ended without an outcome; nothing more will arrive.
    Lost,
}

impl Shell {
    #[must_use]
    pub fn new(settings: SettingsCustom) -> Self {
        Self {
            active_tab: ActiveTab::DuplicateFiles,
            settings,
            scanning: false,
            stop_flag: Arc::new(AtomicBool::new(false)),
            progress: Progress::default(),
            shared_models: Arc::new(StdMutex::new(SharedModels::new())),
        }
    }

    pub fn select_tab(&mut self, tab: ActiveTab) {
        self.active_tab = tab;
    }

    /// Starts a scan: resets the progress and gives the scan a fresh stop flag.
    pub fn start_scan(&mut self) -> Arc<AtomicBool> {
        self.scanning = true;
        self.progress = Progress::default();
        self.stop_flag = Arc::new(AtomicBool::new(false));
        Arc::clone(&self.stop_flag)
    }

    /// Starts the scan of the active tab with the current settings.
    /// `None` when the tab has no ported scan.
    pub fn start(&mut self) -> Option<ScanHandle> {
        let tab = self.active_tab;
        if !supports(tab) {
            return None;
        }
        let stop_flag = self.start_scan();
        let (progress_sender, progress_receiver) = crossbeam_channel::unbounded();
        let data = ScanData {
            progress_sender,
            progress_receiver,
            stop_flag,
            custom_settings: self.settings.clone(),
            shared_models: Arc::clone(&self.shared_models),
        };
        let handle = crate::scan::spawn(tab, data)?;
        Some(handle)
    }

    /// Reads what the scan reported since the last poll.
    pub fn poll(&mut self, handle: &ScanHandle) -> ScanPoll {
        let mut last = None;
        while let Ok(progress) = handle.progress.try_recv() {
            last = Some(progress);
        }
        if let Some(progress) = last {
            let (current, total) = if progress.bytes_to_check > 0 {
                (progress.bytes_checked, progress.bytes_to_check)
            } else {
                (progress.entries_checked as u64, progress.entries_to_check as u64)
            };
            self.update_progress(current, total, progress.label());
        }
        match handle.outcome.try_recv() {
            Ok(outcome) => {
                self.scanning = false;
                ScanPoll::Finished(Box::new(outcome))
            }
            Err(crossbeam_channel::TryRecvError::Empty) => ScanPoll::Running,
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                self.scanning = false;
                ScanPoll::Lost
            }
        }
    }

    /// Asks the running scan to stop; the scan sees it the next time it polls the flag.
    pub fn request_stop(&mut self) {
        self.scanning = false;
        self.stop_flag.store(true, Ordering::SeqCst);
    }

    pub fn update_progress(&mut self, current: u64, total: u64, step_name: impl Into<String>) {
        self.progress = Progress {
            current,
            total,
            step_name: step_name.into(),
        };
    }
}

/// The Fluent key of a tab's name.
#[must_use]
pub fn tab_title_key(tab: ActiveTab) -> &'static str {
    match tab {
        ActiveTab::DuplicateFiles => "tool_duplicate_files",
        ActiveTab::EmptyFolders => "tool_empty_folders",
        ActiveTab::BigFiles => "tool_big_files",
        ActiveTab::EmptyFiles => "tool_empty_files",
        ActiveTab::TemporaryFiles => "tool_temporary_files",
        ActiveTab::SimilarImages => "tool_similar_images",
        ActiveTab::SimilarVideos => "tool_similar_videos",
        ActiveTab::SimilarMusic => "tool_music_duplicates",
        ActiveTab::InvalidSymlinks => "tool_invalid_symlinks",
        ActiveTab::BrokenFiles => "tool_broken_files",
        ActiveTab::BadExtensions => "tool_bad_extensions",
        ActiveTab::BadNames => "tool_bad_names",
        ActiveTab::ExifRemover => "tool_exif_remover",
        ActiveTab::VideoOptimizer => "tool_video_optimizer",
        ActiveTab::DiskUsage => "tool_disk_usage",
        ActiveTab::Settings => "settings_settings",
        ActiveTab::About => "about_title",
    }
}

/// The translated name of a tab.
#[must_use]
pub fn tab_title(tab: ActiveTab) -> String {
    crate::i18n::LANGUAGE_LOADER.get(tab_title_key(tab))
}

/// The Lucide icon of a tab, from the set bundled with GPUI Kit.
#[must_use]
pub fn tab_icon(tab: ActiveTab) -> &'static str {
    match tab {
        ActiveTab::DuplicateFiles => "icons/copy.svg",
        ActiveTab::EmptyFolders => "icons/folder-open.svg",
        ActiveTab::BigFiles => "icons/chart-pie.svg",
        ActiveTab::EmptyFiles => "icons/file-x.svg",
        ActiveTab::TemporaryFiles => "icons/clock.svg",
        ActiveTab::SimilarImages => "icons/image.svg",
        ActiveTab::SimilarVideos => "icons/video.svg",
        ActiveTab::SimilarMusic => "icons/music.svg",
        ActiveTab::InvalidSymlinks => "icons/link-2-off.svg",
        ActiveTab::BrokenFiles => "icons/shield-alert.svg",
        ActiveTab::BadExtensions => "icons/puzzle.svg",
        ActiveTab::BadNames => "icons/tags.svg",
        ActiveTab::ExifRemover => "icons/hash.svg",
        ActiveTab::VideoOptimizer => "icons/clapperboard.svg",
        ActiveTab::DiskUsage => "icons/database.svg",
        ActiveTab::Settings => "icons/settings.svg",
        ActiveTab::About => "icons/info.svg",
    }
}

pub mod disk_view;
pub mod results;
pub mod thumbnails;
pub mod tool_actions;
pub mod tool_bar;
pub mod tool_view;
pub mod view;

#[cfg(test)]
mod tests {
    use super::*;
    use czkawka_core::common::progress_data::{ProgressData, ToolStage};

    #[test]
    fn stop_sets_the_flag_the_running_scan_reads() {
        let mut shell = Shell::new(SettingsCustom::default());
        let scan_flag = shell.start_scan();
        assert!(shell.scanning);
        assert!(!scan_flag.load(Ordering::SeqCst), "a fresh scan must not be told to stop");

        shell.request_stop();

        assert!(scan_flag.load(Ordering::SeqCst), "the running scan must see the stop request");
        assert!(!shell.scanning);
    }

    #[test]
    fn a_new_scan_gets_a_fresh_flag() {
        let mut shell = Shell::new(SettingsCustom::default());
        let first = shell.start_scan();
        shell.request_stop();
        let second = shell.start_scan();

        assert!(first.load(Ordering::SeqCst));
        assert!(!second.load(Ordering::SeqCst));
        assert!(shell.scanning);
    }

    #[test]
    fn selecting_a_tab_changes_it() {
        let mut shell = Shell::new(SettingsCustom::default());
        assert_eq!(shell.active_tab, ActiveTab::DuplicateFiles);
        shell.select_tab(ActiveTab::BadNames);
        assert_eq!(shell.active_tab, ActiveTab::BadNames);
    }

    #[test]
    fn progress_is_reset_by_a_new_scan() {
        let mut shell = Shell::new(SettingsCustom::default());
        shell.start_scan();
        shell.update_progress(40, 100, "Hash");
        assert_eq!(shell.progress.fraction(), 0.4);
        shell.start_scan();
        assert_eq!(shell.progress, Progress::default());
        assert_eq!(shell.progress.fraction(), 0.0);
    }

    fn handle_with_channel() -> (crossbeam_channel::Sender<ScanOutcome>, crossbeam_channel::Sender<ProgressData>, ScanHandle) {
        let (sender, outcome) = crossbeam_channel::bounded(1);
        let (progress_sender, progress) = crossbeam_channel::unbounded();
        (
            sender,
            progress_sender,
            ScanHandle {
                tab: ActiveTab::DuplicateFiles,
                outcome,
                progress: Arc::new(progress),
            },
        )
    }

    fn stopped_outcome(rows: usize) -> ScanOutcome {
        let mut outcome = crate::scan::tests_support::sample_outcome();
        outcome.stopped = true;
        outcome.rows.truncate(rows);
        outcome
    }

    #[test]
    fn a_poll_without_an_outcome_reports_progress_and_keeps_running() {
        let mut shell = Shell::new(SettingsCustom::default());
        shell.start_scan();
        let (sender, progress_sender, handle) = handle_with_channel();
        let _ = progress_sender.send(ProgressData::new(ToolStage::EmptyFilesCheckingContent, 40, 0));

        assert!(matches!(shell.poll(&handle), ScanPoll::Running));
        assert_eq!(shell.progress.current, 0, "nothing of the 40 entries is checked yet");
        assert_eq!(shell.progress.total, 40);
        assert!(!shell.progress.step_name.is_empty(), "the stage is named");
        assert!(shell.scanning);
        drop(sender);
    }

    #[test]
    fn a_stopped_scan_hands_back_its_partial_rows_and_ends_the_scan() {
        let mut shell = Shell::new(SettingsCustom::default());
        shell.start_scan();
        let (sender, _progress_sender, handle) = handle_with_channel();
        sender.send(stopped_outcome(3)).expect("the outcome channel takes one outcome");

        let ScanPoll::Finished(outcome) = shell.poll(&handle) else {
            panic!("a sent outcome must be polled as finished");
        };

        assert!(outcome.stopped);
        assert_eq!(outcome.rows.len(), 3, "the rows found before the stop are shown");
        assert!(!shell.scanning, "nothing runs any more after the outcome");
    }

    #[test]
    fn a_worker_that_ends_without_an_outcome_is_reported_lost() {
        let mut shell = Shell::new(SettingsCustom::default());
        shell.start_scan();
        let (sender, _progress_sender, handle) = handle_with_channel();
        drop(sender);

        assert!(matches!(shell.poll(&handle), ScanPoll::Lost));
        assert!(!shell.scanning, "a lost scan must not leave Stop on screen");
    }

    #[test]
    fn only_a_tab_with_a_ported_scan_starts_one() {
        let mut shell = Shell::new(SettingsCustom::default());
        shell.select_tab(ActiveTab::Settings);
        assert!(shell.start().is_none());
        assert!(!shell.scanning, "a tab without a scan does not pretend to scan");

        shell.select_tab(ActiveTab::DuplicateFiles);
        assert!(shell.start().is_some());
        assert!(shell.scanning);
    }

    #[test]
    fn every_tab_has_a_translated_title() {
        for tab in crate::tabs::ALL_TABS {
            let title = tab_title(tab);
            let key = tab_title_key(tab);
            assert!(!title.is_empty(), "{tab:?} has an empty title");
            assert_ne!(title, key, "{tab:?} has no translation for {key}");
        }
    }

    #[test]
    fn every_tab_has_an_icon_path() {
        for tab in crate::tabs::ALL_TABS {
            assert!(tab_icon(tab).starts_with("icons/"), "{tab:?} has no icon");
            let icon = gpui_kit::AssetSource::load(&gpui_kit::assets::AllAssets, tab_icon(tab)).unwrap();
            assert!(icon.is_some(), "{tab:?} icon {} is not in the bundled icon set", tab_icon(tab));
        }
    }
}
