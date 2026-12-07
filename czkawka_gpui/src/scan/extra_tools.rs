//! The exif remover and the video optimizer. Both list files without groups. The video optimizer
//! has one table for its two modes: the transcode mode leaves the New Dimensions column empty.

use czkawka_core::common::formatting::format_time;
use czkawka_core::common::path_utils::split_path;
use czkawka_core::common::tool_data::CommonData as _;
use czkawka_core::common::traits::Search as _;
use czkawka_core::tools::exif_remover::{ExifEntry, ExifRemover, ExifRemoverParameters};
use czkawka_core::tools::video_optimizer::{
    VideoCropEntry, VideoCropParams, VideoOptimizer, VideoOptimizerMode, VideoOptimizerParameters, VideoTranscodeEntry, VideoTranscodeParams,
};
use humansize::{BINARY, format_size};

use crate::common::split_u64_into_i32s;
use crate::flk;
use crate::rows::{PlainRow, RowContent, flat_rows};
use crate::scan::duplicate::get_dt_timestamp_string;
use crate::scan::{ScanData, ScanOutcome, combo_value, set_common_settings, text_messages_of};
use crate::settings::combo_box::STRING_COMBO_BOX_ITEMS;
use crate::tabs::ActiveTab;

fn base_integers(modified_date: u64, size: u64) -> [i32; 4] {
    let date = split_u64_into_i32s(modified_date);
    let size = split_u64_into_i32s(size);
    [date.0, date.1, size.0, size.1]
}

fn exif_row(entry: &ExifEntry) -> RowContent {
    let (directory, name) = split_path(&entry.path);
    let tags = entry.exif_tags.iter().map(|tag| tag.name.clone()).collect::<Vec<_>>().join(", ");
    let strings = [
        format_size(entry.size, BINARY),
        name,
        directory,
        format!("{} ({tags})", entry.exif_tags.len()),
        get_dt_timestamp_string(entry.modified_date),
        entry.exif_tags.iter().map(|tag| tag.group.clone()).collect::<Vec<_>>().join(","),
        entry.exif_tags.iter().map(|tag| tag.code.to_string()).collect::<Vec<_>>().join(","),
    ];
    let mut integers = base_integers(entry.modified_date, entry.size).to_vec();
    let count = i32::try_from(entry.exif_tags.len()).unwrap_or(i32::MAX);
    integers.push(count);
    (strings.to_vec(), integers)
}

/// The parameters of the video optimizer in the mode of the settings.
fn video_parameters(sd: &ScanData) -> VideoOptimizerParameters {
    let settings = &sd.custom_settings;
    let (mode, crop_detect) = {
        let items = STRING_COMBO_BOX_ITEMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        (
            combo_value(&settings.video_optimizer_mode, &items.video_optimizer_mode),
            combo_value(&settings.video_optimizer_crop_type, &items.video_optimizer_crop_type),
        )
    };
    let thumbnails = (
        settings.video_thumbnails_generate,
        settings.video_thumbnails_percentage,
        settings.video_thumbnails_generate_grid,
        settings.video_thumbnails_grid_tiles_per_side,
    );
    if mode == VideoOptimizerMode::VideoCrop {
        VideoOptimizerParameters::VideoCrop(VideoCropParams::with_custom_params(
            crop_detect,
            settings.video_optimizer_black_pixel_threshold,
            settings.video_optimizer_black_bar_min_percentage,
            settings.video_optimizer_max_samples,
            settings.video_optimizer_min_crop_size,
            thumbnails.0,
            thumbnails.1,
            thumbnails.2,
            thumbnails.3,
        ))
    } else {
        let excluded_codecs = settings
            .video_optimizer_excluded_codecs
            .split(',')
            .map(|codec| codec.trim().to_lowercase())
            .filter(|codec| !codec.is_empty())
            .collect();
        VideoOptimizerParameters::VideoTranscode(VideoTranscodeParams::new(excluded_codecs, thumbnails.0, thumbnails.1, thumbnails.2, thumbnails.3))
    }
}

/// The text columns the two modes share: size, name, folder, codec, dimensions, then what the
/// mode adds in place of the new dimensions.
fn video_strings(
    path: &std::path::Path,
    size: u64,
    codec: &str,
    width: u32,
    height: u32,
    new_dimensions: String,
    duration: f64,
    bitrate: Option<u64>,
    modified_date: u64,
) -> [String; 10] {
    let (directory, name) = split_path(path);
    let seconds = duration.max(0.0) as u64;
    [
        format_size(size, BINARY),
        name,
        directory,
        codec.to_string(),
        format!("{width}x{height}"),
        new_dimensions,
        format!("{}:{:02}", seconds / 60, seconds % 60),
        bitrate.map_or_else(String::new, |bits| format!("{} kb/s", bits / 1000)),
        get_dt_timestamp_string(modified_date),
        String::new(),
    ]
}

fn video_integers(modified_date: u64, size: u64, width: u32, height: u32, rectangle: (u32, u32, u32, u32), pixels_diff: u64, duration: f64, bitrate: Option<u64>) -> Vec<i32> {
    let mut integers = base_integers(modified_date, size).to_vec();
    let bitrate = split_u64_into_i32s(bitrate.unwrap_or(0));
    let to_i32 = |value: u64| i32::try_from(value).unwrap_or(i32::MAX);
    integers.extend([
        to_i32(u64::from(width) * u64::from(height)),
        to_i32(pixels_diff),
        width as i32,
        height as i32,
        rectangle.0 as i32,
        rectangle.1 as i32,
        rectangle.2 as i32,
        rectangle.3 as i32,
        (duration.max(0.0) * 100.0) as i32,
        bitrate.0,
        bitrate.1,
    ]);
    integers
}

fn transcode_row(entry: &VideoTranscodeEntry) -> RowContent {
    let strings = video_strings(
        &entry.path,
        entry.size,
        &entry.codec,
        entry.width,
        entry.height,
        String::new(),
        entry.duration,
        entry.bitrate,
        entry.modified_date,
    );
    let integers = video_integers(entry.modified_date, entry.size, entry.width, entry.height, (0, 0, 0, 0), 0, entry.duration, entry.bitrate);
    (strings.to_vec(), integers)
}

/// A crop entry whose rectangle is unusable, because its right edge is left of its left one.
fn unusable(entry: &VideoCropEntry) -> bool {
    let (left, top, right, bottom) = entry.new_image_dimensions;
    left > right || top > bottom
}

fn crop_row(entry: &VideoCropEntry) -> Option<RowContent> {
    if unusable(entry) {
        return None;
    }
    let (left, top, right, bottom) = entry.new_image_dimensions;
    let (new_width, new_height) = (right - left, bottom - top);
    let new_dimensions = format!("{new_width}x{new_height} ({}x{})", entry.width - new_width, entry.height - new_height);
    let strings = video_strings(
        &entry.path,
        entry.size,
        &entry.codec,
        entry.width,
        entry.height,
        new_dimensions,
        entry.duration,
        entry.bitrate,
        entry.modified_date,
    );
    let pixels_diff = u64::from(entry.width) * u64::from(entry.height) - u64::from(new_width) * u64::from(new_height);
    let integers = video_integers(
        entry.modified_date,
        entry.size,
        entry.width,
        entry.height,
        entry.new_image_dimensions,
        pixels_diff,
        entry.duration,
        entry.bitrate,
    );
    Some((strings.to_vec(), integers))
}

pub fn run_exif_remover(sd: &ScanData) -> ScanOutcome {
    let settings = &sd.custom_settings;
    let ignored_tags = settings
        .ignored_exif_tags
        .split(',')
        .map(|tag| tag.trim().to_string())
        .filter(|tag| !tag.is_empty())
        .collect();
    let mut tool = ExifRemover::new(ExifRemoverParameters::new(ignored_tags));
    set_common_settings(&mut tool, settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));
    let info = tool.get_information();
    let mut files = tool.get_exif_files().clone();
    let stopped = tool.get_stopped_search();
    let (critical, messages) = text_messages_of(&tool);
    // The files with the most tags first, like Krokiet.
    files.sort_unstable_by_key(|file| std::cmp::Reverse(file.exif_tags.len()));
    let rows = flat_rows(files, |entry| exif_row(&entry));
    let summary = if info.number_of_files_with_exif == 0 {
        String::new()
    } else {
        flk!(
            "rust_found_exif_files",
            items_found = info.number_of_files_with_exif,
            time = format_time(info.scanning_time)
        )
    };
    sd.shared_models.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).shared_exif_remover_state = Some(tool);
    ScanOutcome {
        tab: ActiveTab::ExifRemover,
        rows,
        critical,
        messages,
        summary,
        stopped,
        items_found: info.number_of_files_with_exif,
        groups: 0,
        chart: None,
    }
}

pub fn run_video_optimizer(sd: &ScanData) -> ScanOutcome {
    let params = video_parameters(sd);
    let crop = matches!(params, VideoOptimizerParameters::VideoCrop(_));
    let mut tool = VideoOptimizer::new(params);
    set_common_settings(&mut tool, &sd.custom_settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));
    let info = tool.get_information();
    let stopped = tool.get_stopped_search();
    let (critical, messages) = text_messages_of(&tool);
    let found = if crop { info.number_of_videos_to_crop } else { info.number_of_videos_to_transcode };
    let rows = if crop {
        tool.get_video_crop_entries().iter().filter_map(crop_row).map(PlainRow::item).collect()
    } else {
        flat_rows(tool.get_video_transcode_entries().clone(), |entry| transcode_row(&entry))
    };
    let summary = if found == 0 {
        String::new()
    } else {
        flk!("rust_found_video_optimizer", items_found = found, time = format_time(info.scanning_time))
    };
    sd.shared_models.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).shared_video_optimizer_state = Some(tool);
    ScanOutcome {
        tab: ActiveTab::VideoOptimizer,
        rows,
        critical,
        messages,
        summary,
        stopped,
        items_found: found,
        groups: 0,
        chart: None,
    }
}

/// Runs a tool on a worker thread and returns where its outcome will arrive.
macro_rules! spawn_tool {
    ($spawn:ident, $run:path) => {
        pub fn $spawn(sd: ScanData) -> crossbeam_channel::Receiver<ScanOutcome> {
            let (sender, receiver) = crossbeam_channel::bounded(1);
            std::thread::Builder::new()
                .stack_size(czkawka_core::common::consts::DEFAULT_THREAD_SIZE)
                .spawn(move || {
                    let _ = sender.send($run(&sd));
                })
                .expect("A scan thread could not be started, so nothing can be searched");
            receiver
        }
    };
}

spawn_tool!(spawn_exif_remover, run_exif_remover);
spawn_tool!(spawn_video_optimizer, run_video_optimizer);
