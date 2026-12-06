//! The three media tools: similar images, similar videos and same music. Each lists groups, like
//! the duplicate tool: an empty header row, then one row per file of the group.

use czkawka_core::common::formatting::format_time;
use czkawka_core::common::path_utils::split_path;
use czkawka_core::common::tool_data::CommonData as _;
use czkawka_core::common::traits::Search as _;
use czkawka_core::tools::same_music::{MusicEntry, MusicSimilarity, SameMusic, SameMusicParameters};
use czkawka_core::tools::similar_images::{ImagesEntry, SimilarImages, SimilarImagesParameters};
use czkawka_core::tools::similar_videos::{SimilarVideos, SimilarVideosParameters, VideosEntry};
use humansize::{BINARY, format_size};

use crate::common::split_u64_into_i32s;
use crate::flk;
use crate::rows::{RowContent, grouped_rows};
use crate::scan::duplicate::get_dt_timestamp_string;
use crate::scan::{ScanData, ScanOutcome, combo_value, set_common_settings, text_messages_of};
use crate::settings::combo_box::STRING_COMBO_BOX_ITEMS;
use crate::tabs::ActiveTab;

/// The integer columns shared by the three tools: date, size, then the tool's own values.
/// The pixel count of an image, clamped to what an integer column holds.
fn pixels(width: u32, height: u32) -> i32 {
    i32::try_from(u64::from(width) * u64::from(height)).unwrap_or(i32::MAX)
}

fn base_integers(modified_date: u64, size: u64) -> [i32; 4] {
    let date = split_u64_into_i32s(modified_date);
    let size = split_u64_into_i32s(size);
    [date.0, date.1, size.0, size.1]
}

fn image_row(entry: &ImagesEntry) -> RowContent {
    let (directory, name) = split_path(&entry.path);
    let similarity = entry.difference.to_string();
    let strings = [
        similarity,
        format_size(entry.size, BINARY),
        format!("{}x{}", entry.width, entry.height),
        name,
        directory,
        get_dt_timestamp_string(entry.modified_date),
    ];
    let mut integers = base_integers(entry.modified_date, entry.size).to_vec();
    integers.extend([entry.width as i32, entry.height as i32, pixels(entry.width, entry.height), entry.difference as i32]);
    (strings.to_vec(), integers)
}

pub fn search_similar_images(sd: &ScanData) -> (SimilarImages, Vec<Vec<ImagesEntry>>) {
    let settings = &sd.custom_settings;
    let (hash_size, hash_alg, image_filter, geometric_invariance) = {
        let items = STRING_COMBO_BOX_ITEMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        (
            combo_value(&settings.similar_images_sub_hash_size, &items.hash_size),
            combo_value(&settings.similar_images_sub_hash_alg, &items.image_hash_alg),
            combo_value(&settings.similar_images_sub_resize_algorithm, &items.resize_algorithm),
            combo_value(&settings.similar_images_sub_geometric_invariance, &items.image_geometric_invariance),
        )
    };
    let hash_size = if [8, 16, 32, 64].contains(&hash_size) { hash_size } else { 16 };
    let params = SimilarImagesParameters::new(
        settings.similar_images_sub_similarity.max(0) as u32,
        hash_size,
        hash_alg,
        image_filter,
        settings.similar_images_sub_ignore_same_size,
        settings.similar_images_sub_ignore_same_resolution,
        geometric_invariance,
    );
    let mut tool = SimilarImages::new(params);
    set_common_settings(&mut tool, settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));
    let groups = tool.get_similar_images().clone();
    (tool, groups)
}

pub fn run_similar_images(sd: &ScanData) -> ScanOutcome {
    let (tool, groups) = search_similar_images(sd);
    let info = tool.get_information();
    let rows = grouped_rows(groups.into_iter().map(|files| (None, files)).collect(), |entry| image_row(&entry));
    let summary = if info.number_of_duplicates == 0 {
        String::new()
    } else {
        flk!(
            "rust_found_similar_images",
            items_found = info.number_of_duplicates,
            groups = info.number_of_groups,
            time = format_time(info.scanning_time)
        )
    };
    let stopped = tool.get_stopped_search();
    let (critical, messages) = text_messages_of(&tool);
    sd.shared_models.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).shared_similar_images_state = Some(tool);
    ScanOutcome {
        tab: ActiveTab::SimilarImages,
        rows,
        critical,
        messages,
        summary,
        stopped,
        items_found: info.number_of_duplicates,
        groups: info.number_of_groups,
        chart: None,
    }
}

fn video_row(entry: &VideosEntry) -> RowContent {
    let (directory, name) = split_path(&entry.path);
    let strings = [
        format_size(entry.size, BINARY),
        name,
        directory,
        format!("{}x{}", entry.width.unwrap_or(0), entry.height.unwrap_or(0)),
        entry
            .duration
            .map(|seconds| format!("{}:{:02}", seconds as u64 / 60, seconds as u64 % 60))
            .unwrap_or_default(),
        entry.bitrate.map(|bits| format!("{} kb/s", bits / 1000)).unwrap_or_default(),
        entry.fps.map(|fps| format!("{fps:.2}")).unwrap_or_default(),
        entry.codec.clone().unwrap_or_default(),
        get_dt_timestamp_string(entry.modified_date),
        String::new(),
    ];
    let mut integers = base_integers(entry.modified_date, entry.size).to_vec();
    let bitrate = split_u64_into_i32s(entry.bitrate.unwrap_or(0));
    integers.extend([
        bitrate.0,
        bitrate.1,
        entry.duration.unwrap_or(0.0) as i32,
        entry.fps.unwrap_or(0.0).mul_add(100.0, 0.0) as i32,
        pixels(entry.width.unwrap_or(0), entry.height.unwrap_or(0)),
    ]);
    (strings.to_vec(), integers)
}

fn music_row(entry: &MusicEntry) -> RowContent {
    let (directory, name) = split_path(&entry.path);
    let strings = [
        format_size(entry.size, BINARY),
        name,
        entry.track_title.clone(),
        entry.track_artist.clone(),
        entry.year.clone(),
        entry.bitrate.to_string(),
        format!("{}:{:02}", entry.length / 60, entry.length % 60),
        entry.genre.clone(),
        directory,
        get_dt_timestamp_string(entry.modified_date),
    ];
    let mut integers = base_integers(entry.modified_date, entry.size).to_vec();
    let bitrate = split_u64_into_i32s(u64::from(entry.bitrate));
    integers.extend([bitrate.0, bitrate.1, entry.length as i32]);
    (strings.to_vec(), integers)
}

pub fn search_same_music(sd: &ScanData) -> (SameMusic, Vec<Vec<MusicEntry>>) {
    let settings = &sd.custom_settings;
    let check_type = {
        let items = STRING_COMBO_BOX_ITEMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        combo_value(&settings.similar_music_sub_audio_check_type, &items.audio_check_type)
    };
    let mut similarity = MusicSimilarity::NONE;
    for (enabled, flag) in [
        (settings.similar_music_sub_title, MusicSimilarity::TRACK_TITLE),
        (settings.similar_music_sub_artist, MusicSimilarity::TRACK_ARTIST),
        (settings.similar_music_sub_year, MusicSimilarity::YEAR),
        (settings.similar_music_sub_length, MusicSimilarity::LENGTH),
        (settings.similar_music_sub_genre, MusicSimilarity::GENRE),
        (settings.similar_music_sub_bitrate, MusicSimilarity::BITRATE),
    ] {
        if enabled {
            similarity |= flag;
        }
    }
    if similarity.is_empty() {
        similarity = MusicSimilarity::TRACK_TITLE;
    }
    let params = SameMusicParameters::new(
        similarity,
        settings.similar_music_sub_approximate_comparison,
        check_type,
        settings.similar_music_sub_minimal_fragment_duration_value,
        f64::from(settings.similar_music_sub_maximum_difference_value),
        settings.similar_music_compare_fingerprints_only_with_similar_titles,
    );
    let mut tool = SameMusic::new(params);
    set_common_settings(&mut tool, settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));
    let groups = tool.get_duplicated_music_entries().clone();
    (tool, groups)
}

pub fn run_same_music(sd: &ScanData) -> ScanOutcome {
    let (tool, groups) = search_same_music(sd);
    let info = tool.get_information();
    let rows = grouped_rows(groups.into_iter().map(|files| (None, files)).collect(), |entry| music_row(&entry));
    let summary = if info.number_of_duplicates == 0 {
        String::new()
    } else {
        flk!(
            "rust_found_similar_music_files",
            items_found = info.number_of_duplicates,
            groups = info.number_of_groups,
            time = format_time(info.scanning_time)
        )
    };
    let stopped = tool.get_stopped_search();
    let (critical, messages) = text_messages_of(&tool);
    sd.shared_models.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).shared_same_music_state = Some(tool);
    ScanOutcome {
        tab: ActiveTab::SimilarMusic,
        rows,
        critical,
        messages,
        summary,
        stopped,
        items_found: info.number_of_duplicates,
        groups: info.number_of_groups,
        chart: None,
    }
}

pub fn search_similar_videos(sd: &ScanData) -> (SimilarVideos, Vec<Vec<VideosEntry>>) {
    let settings = &sd.custom_settings;
    let params = SimilarVideosParameters::new(
        settings.similar_videos_sub_similarity,
        settings.similar_videos_sub_ignore_same_size,
        settings.similar_videos_sub_ignore_same_resolution,
        settings.similar_videos_skip_forward_amount,
        settings.similar_videos_vid_hash_duration,
        settings.similar_videos_crop_detect,
        settings.similar_videos_window_count,
        f64::from(settings.similar_videos_duration_tolerance_pct),
        f64::from(settings.similar_videos_min_matching_windows),
        f64::from(settings.similar_videos_subclip_min_match),
        settings.video_thumbnails_generate,
        settings.video_thumbnails_percentage,
        settings.video_thumbnails_generate_grid,
        settings.video_thumbnails_grid_tiles_per_side,
        settings.similar_videos_audio_check_content,
        f64::from(settings.similar_videos_audio_similarity_percent),
        f64::from(settings.similar_videos_audio_maximum_difference),
        f64::from(settings.similar_videos_audio_length_ratio),
        settings.similar_videos_audio_min_duration_seconds,
    );
    let mut tool = SimilarVideos::new(params);
    set_common_settings(&mut tool, settings, &sd.stop_flag);
    tool.search(&sd.stop_flag, Some(&sd.progress_sender));
    let groups = tool.get_similar_videos().clone();
    (tool, groups)
}

pub fn run_similar_videos(sd: &ScanData) -> ScanOutcome {
    let (tool, groups) = search_similar_videos(sd);
    let info = tool.get_information();
    let rows = grouped_rows(groups.into_iter().map(|files| (None, files)).collect(), |entry| video_row(&entry));
    let summary = if info.number_of_duplicates == 0 {
        String::new()
    } else {
        flk!(
            "rust_found_similar_videos",
            items_found = info.number_of_duplicates,
            groups = info.number_of_groups,
            time = format_time(info.scanning_time)
        )
    };
    let stopped = tool.get_stopped_search();
    let (critical, messages) = text_messages_of(&tool);
    sd.shared_models.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).shared_similar_videos_state = Some(tool);
    ScanOutcome {
        tab: ActiveTab::SimilarVideos,
        rows,
        critical,
        messages,
        summary,
        stopped,
        items_found: info.number_of_duplicates,
        groups: info.number_of_groups,
        chart: None,
    }
}

/// Runs a tool on a worker thread and returns where its outcome will arrive.
macro_rules! spawn_media_tool {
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

spawn_media_tool!(spawn_similar_images, run_similar_images);
spawn_media_tool!(spawn_similar_videos, run_similar_videos);
spawn_media_tool!(spawn_same_music, run_same_music);
