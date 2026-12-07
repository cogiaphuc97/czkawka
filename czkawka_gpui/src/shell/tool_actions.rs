//! What the buttons of the dialogs start: selection rules, sorting, and the file operations that
//! run off the UI thread and report back to the status line of the tool view.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use czkawka_core::common::traits::FixingItems as _;
use czkawka_core::tools::video_optimizer::{HardwareEncoder, NoiseReductionMethod, VideoCodec, VideoCropFixParams, VideoOptimizerFixParams, VideoTranscodeFixParams};
use gpui_kit::{App, Context, WeakEntity, Window};

use super::results::Results;
use super::tool_view::{Removal, ToolView};
use crate::dialogs::{Action, export, rules};
use crate::file_actions::organize;
use crate::flk;
use crate::rows::PlainRow;

/// The name of the first ticked file, for the rename field.
pub(crate) fn first_ticked_name(results: &Results) -> String {
    rows_of(results)
        .iter()
        .find(|row| row.checked)
        .map_or_else(String::new, |row| row.content().0.get(1).cloned().unwrap_or_default())
}

fn rows_of(results: &Results) -> Vec<PlainRow> {
    results.rows.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

/// Hands an action of a dialog button to the view.
pub fn run_action(action: Action, answer: Option<&str>, view: &WeakEntity<ToolView>, window: &mut Window, cx: &mut App) {
    if let Err(error) = view.update(cx, |view, cx| view.run_action(action, answer, window, cx)) {
        log::warn!("The dialog answer was dropped because the tool view is gone: {error}");
    }
}

impl ToolView {
    /// The action a dialog button asked for. File operations run off the UI thread; what they
    /// did is shown in the status line.
    pub fn run_action(&mut self, action: Action, answer: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let answer = answer.unwrap_or("");
        match action {
            Action::ClearResults => self.replace_rows(Vec::new(), cx),
            Action::Select(rule) => {
                let mut rows = rows_of(&self.results);
                let count = rule.apply(&mut rows);
                self.notice(flk!("popup_custom_matched_text", count = count), cx);
                self.replace_rows(rows, cx);
            }
            Action::Sort(column, order) => {
                if let Err(error) = self.results.sort(self.tab, column + 1, order) {
                    self.notice(error.to_string(), cx);
                }
                self.refresh_table(cx);
            }
            Action::Filter(select) => self.filter(answer, select, window, cx),
            Action::Remove(removal) => self.remove(removal, cx),
            Action::RenameTicked => self.rename(rules::renames(self.tab, &rows_of(&self.results)), cx),
            Action::RenameOne => self.rename_one(answer, window, cx),
            Action::Move => self.move_files(PathBuf::from(answer), cx),
            Action::CreateDirectories => Self::create_directories(answer, cx),
            Action::Export => self.export(PathBuf::from(answer), window, cx),
            Action::CleanExif => self.clean_exif(cx),
            Action::ReencodeVideo => self.reencode_videos(cx),
            Action::CropVideo => self.crop_videos(window, cx),
            Action::CleanCache => Self::clean_cache(cx),
        }
    }

    pub(crate) fn notice(&mut self, text: String, cx: &mut Context<Self>) {
        self.results.notice = text;
        cx.notify();
    }

    /// Replaces the rows of the table.
    fn replace_rows(&self, rows: Vec<PlainRow>, cx: &mut Context<Self>) {
        *self.results.rows.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = rows;
        self.refresh_table(cx);
    }

    fn filter(&mut self, text: &str, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        let filter = match rules::parse_filter(self.tab, text) {
            Ok(filter) => filter,
            Err(reason) => {
                crate::dialogs::error(reason, window, cx);
                return;
            }
        };
        let mut rows = rows_of(&self.results);
        let count = filter.apply(self.tab, &mut rows, select);
        self.notice(flk!("popup_custom_matched_text", count = count), cx);
        self.replace_rows(rows, cx);
    }

    /// Removes the ticked files on a worker thread and reports what was done.
    fn remove(&mut self, removal: Removal, cx: &mut Context<Self>) {
        let paths = self.results.checked_paths(self.tab);
        if paths.is_empty() {
            self.notice(flk!("rust_no_files_deleted"), cx);
            return;
        }
        let to_trash = removal == Removal::Trash;
        let removed = cx
            .background_executor()
            .spawn(async move { crate::file_actions::delete::remove_files(&paths, to_trash, false, &AtomicBool::new(false)) });
        cx.spawn(async move |this, cx| {
            let removal = removed.await;
            let _ = this.update(cx, |view, cx| view.removal_finished(&removal, cx));
        })
        .detach();
    }

    /// Renames the planned files on a worker thread and reports what was done.
    fn rename(&mut self, plan: Vec<(PathBuf, PathBuf)>, cx: &mut Context<Self>) {
        if plan.is_empty() {
            self.notice(flk!("rust_no_files_renamed"), cx);
            return;
        }
        let tab = self.tab;
        let report = cx.background_executor().spawn(async move { organize::rename(&plan) });
        cx.spawn(async move |this, cx| {
            let report = report.await;
            let _ = this.update(cx, |view, cx| {
                view.notice(
                    flk!("rust_rename_summary", renamed = report.done.len(), failed = report.failed.len(), total = report.total()),
                    cx,
                );
                view.results.forget(tab, &report.done);
                view.refresh_table(cx);
            });
        })
        .detach();
    }

    fn rename_one(&mut self, new_name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.results.checked_paths(self.tab).into_iter().next() else {
            self.notice(flk!("rust_no_files_renamed"), cx);
            return;
        };
        match organize::renamed(&path, new_name) {
            Ok(target) => self.rename(vec![(path, target)], cx),
            Err(error) => crate::dialogs::error(crate::i18n::LANGUAGE_LOADER.get(error.message_key()), window, cx),
        }
    }

    fn move_files(&mut self, destination: PathBuf, cx: &mut Context<Self>) {
        let paths = self.results.checked_paths(self.tab);
        if paths.is_empty() {
            self.notice(flk!("rust_no_files_moved"), cx);
            return;
        }
        let tab = self.tab;
        let moved = cx.background_executor().spawn(async move { organize::move_files(&paths, &destination, false) });
        cx.spawn(async move |this, cx| {
            let report = moved.await;
            let _ = this.update(cx, |view, cx| {
                view.notice(
                    flk!("rust_move_summary", moved = report.done.len(), failed = report.failed.len(), total = report.total()),
                    cx,
                );
                view.results.forget(tab, &report.done);
                view.refresh_table(cx);
            });
        })
        .detach();
    }

    fn create_directories(lines: &str, cx: &Context<Self>) {
        let paths: Vec<PathBuf> = lines.lines().map(str::trim).filter(|line| !line.is_empty()).map(PathBuf::from).collect();
        let created = cx.background_executor().spawn(async move { organize::create_directories(&paths) });
        cx.spawn(async move |this, cx| {
            let report = created.await;
            let _ = this.update(cx, |view, cx| {
                view.notice(flk!("popup_created_directories_text", created = report.done.len(), failed = report.failed.len()), cx);
            });
        })
        .detach();
    }

    /// Writes the files of the core (`PrintResults`) and a CSV file of the table.
    fn export(&self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let models = Arc::clone(&self.context.shared_models);
        let tab = self.tab;
        if !folder.is_dir() {
            crate::dialogs::error(format!("{}: {}", crate::i18n::LANGUAGE_LOADER.get("popup_error_title"), folder.display()), window, cx);
            return;
        }
        if !models.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).has_results(tab) {
            crate::dialogs::error(flk!("popup_no_scanned_tool_text"), window, cx);
            return;
        }
        let rows = rows_of(&self.results);
        let saved = cx.background_executor().spawn(async move {
            models
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .save_results(tab, &folder.to_string_lossy())?;
            let path = folder.join(export::file_name(tab).unwrap_or("results.csv"));
            std::fs::write(&path, export::csv(tab, &rows)).map_err(|error| error.to_string())?;
            Ok::<_, String>(folder.to_string_lossy().to_string())
        });
        cx.spawn(async move |this, cx| {
            let saved = saved.await;
            let _ = this.update(cx, |view, cx| {
                view.notice(saved.map_or_else(|error| error, |folder| flk!("popup_saved_to_text", path = folder)), cx);
            });
        })
        .detach();
    }

    /// Removes the tags the rows name from every ticked file, in place.
    fn clean_exif(&mut self, cx: &mut Context<Self>) {
        let files: Vec<(PathBuf, Vec<(u16, String)>)> = rows_of(&self.results)
            .iter()
            .filter(|row| row.checked)
            .filter_map(|row| Some((crate::columns::row_path(self.tab, row)?, rules::exif_tags(row))))
            .collect();
        if files.is_empty() {
            self.notice(flk!("rust_no_exif_cleaned"), cx);
            return;
        }
        let cleaned = cx.background_executor().spawn(async move {
            files
                .into_iter()
                .filter(|(_, tags)| !tags.is_empty())
                .map(|(path, tags)| czkawka_core::tools::exif_remover::core::clean_exif_tags(&path.to_string_lossy(), &tags, true))
                .fold(
                    (0, 0),
                    |(cleaned, failed), result| if result.is_ok() { (cleaned + 1, failed) } else { (cleaned, failed + 1) },
                )
        });
        cx.spawn(async move |this, cx| {
            let (done, failed): (usize, usize) = cleaned.await;
            let total = done + failed;
            let _ = this.update(cx, |view, cx| {
                view.notice(flk!("rust_clean_exif_summary", cleaned = done, failed = failed, total = total), cx);
            });
        })
        .detach();
    }

    /// Makes every ticked video smaller with the options of the settings.
    fn reencode_videos(&mut self, cx: &mut Context<Self>) {
        let settings = &self.context.settings;
        let size = |ints: &[i32], from: usize| {
            ints.get(from)
                .zip(ints.get(from + 1))
                .map_or(0, |(one, two)| crate::common::connect_i32_into_u64(*one, *two))
        };
        let videos: Vec<(PathBuf, u64)> = rows_of(&self.results)
            .iter()
            .filter(|row| row.checked)
            .filter_map(|row| Some((crate::columns::row_path(self.tab, row)?, size(&row.content().1, 2))))
            .collect();
        if videos.is_empty() {
            self.notice(flk!("rust_no_videos_optimized"), cx);
            return;
        }
        let params = VideoTranscodeFixParams {
            codec: settings.video_optimizer_video_codec.parse().unwrap_or(VideoCodec::H264),
            hardware_encoder: HardwareEncoder::default(),
            quality: settings.video_optimizer_video_quality,
            fail_if_not_smaller: settings.video_optimizer_fail_if_bigger,
            overwrite_original: settings.video_optimizer_overwrite_files,
            max_dimensions: settings
                .video_optimizer_limit_video_size
                .then_some((settings.video_optimizer_max_width, settings.video_optimizer_max_height)),
            max_fps: settings.popup_reencode_video_limit_fps.then_some(settings.popup_reencode_video_max_fps),
            noise_reduction: settings.video_optimizer_noise_reduction.parse().unwrap_or(NoiseReductionMethod::None),
            noise_reduction_strength: settings.video_optimizer_noise_reduction_strength,
            custom_ffmpeg_command: None,
        };
        let optimized = cx.background_executor().spawn(async move {
            let stop_flag = Arc::new(AtomicBool::new(false));
            videos
                .into_iter()
                .filter(|(path, original)| czkawka_core::tools::video_optimizer::core::process_video(&stop_flag, &path.to_string_lossy(), *original, &params).is_ok())
                .count()
        });
        let total = self.results.checked_count();
        cx.spawn(async move |this, cx| {
            let done: usize = optimized.await;
            let failed = total - done;
            let _ = this.update(cx, |view, cx| {
                view.notice(flk!("rust_optimize_video_summary", optimized = done, failed = failed, total = total), cx);
            });
        })
        .detach();
    }

    /// Crops the black bars. The core crops every video of its result, so all of them have to be
    /// ticked; then the result of the scan is gone and has to be scanned again.
    fn crop_videos(&self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = rows_of(&self.results);
        let items = rows.iter().filter(|row| !row.is_header()).count();
        if items == 0 || rows.iter().filter(|row| row.checked).count() != items {
            crate::dialogs::error(flk!("popup_crop_needs_every_video_text"), window, cx);
            return;
        }
        let settings = self.context.settings.clone();
        let models = Arc::clone(&self.context.shared_models);
        let cropped = cx.background_executor().spawn(async move {
            let mechanism = {
                let items = crate::settings::combo_box::STRING_COMBO_BOX_ITEMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                crate::scan::combo_value(&settings.video_optimizer_crop_type, &items.video_optimizer_crop_type)
            };
            let params = VideoCropFixParams {
                overwrite_original: settings.popup_crop_video_overwrite_files,
                target_codec: None,
                quality: None,
                crop_mechanism: mechanism,
            };
            let mut models = models.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let Some(tool) = models.shared_video_optimizer_state.as_mut() else {
                return Err(String::from("The scan result is gone"));
            };
            tool.fix_items(&Arc::new(AtomicBool::new(false)), None, VideoOptimizerFixParams::VideoCrop(params));
            Ok(())
        });
        cx.spawn(async move |this, cx| {
            let cropped = cropped.await;
            let _ = this.update(cx, |view, cx| {
                let text = cropped.map_or_else(|error| error, |()| flk!("rust_optimize_video_summary", optimized = items, failed = 0, total = items));
                view.notice(text, cx);
            });
        })
        .detach();
    }

    /// Removes outdated cache entries on a worker thread and reports what it did.
    fn clean_cache(cx: &Context<Self>) {
        let cleaned = cx
            .background_executor()
            .spawn(async move { czkawka_core::common::cache::clean_all_cache_files(&Arc::new(AtomicBool::new(false)), None) });
        cx.spawn(async move |this, cx| {
            let cleaned = cleaned.await;
            let _ = this.update(cx, |view, cx| {
                let text = match cleaned {
                    Err(error) => error,
                    Ok(stats) => format!(
                        "{} {}",
                        flk!(
                            "rust_cache_entries_stats",
                            removed = stats.total_entries_removed,
                            all = stats.total_entries_before,
                            left = stats.total_entries_left
                        ),
                        flk!(
                            "rust_cache_size_reduced",
                            size = humansize::format_size(stats.total_size_before.saturating_sub(stats.total_size_after), humansize::BINARY)
                        )
                    ),
                };
                view.notice(text, cx);
            });
        })
        .detach();
    }
}
