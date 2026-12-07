//! The exif remover, the video optimizer and the export of a result, on a tree of this run.

use std::path::{Path, PathBuf};
use std::time::Duration;

use little_exif::exif_tag::ExifTag;

use super::ScanOutcome;
use super::extra_tools::{run_exif_remover, run_video_optimizer};
use super::tests::{SCAN_LOCK, scan_data, set_config_path_once, settings_for};
use crate::dialogs::export;
use crate::tabs::ActiveTab;

fn tree(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../target")
        .join(format!("czkawka_gpui_extra_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    set_config_path_once();
    root
}

/// A small JPEG that holds `count` different EXIF text tags.
fn jpeg_with_exif(path: &Path, count: usize) {
    image::RgbImage::from_fn(500, 500, |x, y| {
        image::Rgb([((x * 31 + y * 17) % 251) as u8, ((x * y * 13) % 251) as u8, ((x + y * 7) % 251) as u8])
    })
    .save(path)
    .unwrap();
    let mut metadata = little_exif::metadata::Metadata::new();
    for tag in [
        &little_exif::exif_tag::ExifTag::ImageDescription("first".into()),
        &ExifTag::Artist("second".into()),
        &ExifTag::Software("third".into()),
    ]
    .into_iter()
    .take(count)
    {
        metadata.set_tag(tag.clone());
    }
    metadata.write_to_file(path).unwrap();
}

#[test]
fn the_exif_tool_lists_files_with_their_tags_and_the_most_tags_first() {
    let _lock = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree("exif");
    jpeg_with_exif(&root.join("one.jpg"), 1);
    jpeg_with_exif(&root.join("two.jpg"), 2);
    jpeg_with_exif(&root.join("three.jpg"), 3);
    std::fs::write(root.join("plain.txt"), "no image").unwrap();

    let data = scan_data(&root, settings_for(&root));
    let outcome = run_exif_remover(&data);

    let names: Vec<String> = outcome.rows.iter().map(|row| row.content().0[1].clone()).collect();
    assert_eq!(names, ["three.jpg", "two.jpg", "one.jpg"], "most tags first, the text file is not listed");
    let three = &outcome.rows[0].content().0;
    assert_eq!(three[6], "315,270,305", "the numbers of the three tags in the order of their names");
    assert!(outcome.summary.contains(&outcome.rows.len().to_string()), "{}", outcome.summary);
    assert_eq!(outcome.items_found, 3);
    assert!(
        data.shared_models
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .has_results(ActiveTab::ExifRemover)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_video_tool_runs_and_lists_nothing_without_ffprobe() {
    let _lock = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree("video");
    std::fs::write(root.join("clip.mp4"), vec![0u8; 20_000]).unwrap();
    let data = scan_data(&root, settings_for(&root));

    let outcome = run_video_optimizer(&data);

    // ffprobe reads the videos; without it the tool refuses or finds nothing.
    let ffmpeg = czkawka_core::common::ffmpeg_utils::check_if_ffprobe_ffmpeg_exists();
    assert_eq!(outcome.critical.is_none(), ffmpeg, "{:?} / ffmpeg present: {ffmpeg}", outcome.critical);
    assert_eq!(outcome.tab, ActiveTab::VideoOptimizer);
    assert!(outcome.critical.is_none() || outcome.rows.is_empty(), "a refused scan lists nothing");
    assert!(outcome.critical.is_some() || outcome.items_found == 0, "a broken file is not a video to optimize");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_export_writes_the_files_of_the_core_and_a_csv_file() {
    let _lock = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree("export");
    let content = vec![7u8; 20_000];
    std::fs::write(root.join("first.bin"), &content).unwrap();
    std::fs::write(root.join("second.bin"), &content).unwrap();
    let data = scan_data(&root, settings_for(&root));
    let models = data.shared_models.clone();
    let outcome: ScanOutcome = super::duplicate::spawn(data)
        .recv_timeout(Duration::from_secs(120))
        .expect("the scan did not finish in time");
    assert_eq!(outcome.items_found, 1, "the tool counts groups: {}", outcome.summary);
    assert_eq!(outcome.rows.iter().filter(|row| !row.is_header()).count(), 2, "one row per copy");

    let folder = root.join("out");
    std::fs::create_dir_all(&folder).unwrap();
    let models = models.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    let saved = models.save_results(ActiveTab::DuplicateFiles, folder.to_str().expect("The path is UTF-8"));

    assert!(saved.is_ok(), "{saved:?}");
    for name in ["results_duplicates.txt", "results_duplicates_pretty.json", "results_duplicates_compact.json"] {
        let text = std::fs::read_to_string(folder.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(text.contains("first.bin"), "{name} names the file: {text}");
    }
    let csv = folder.join(export::file_name(ActiveTab::DuplicateFiles).expect("The tool has a CSV file"));
    std::fs::write(&csv, export::csv(ActiveTab::DuplicateFiles, &outcome.rows)).unwrap();
    let text = std::fs::read_to_string(&csv).unwrap();
    assert_eq!(text.lines().count(), 3, "the names of the columns and two files:\n{text}");
    assert!(text.contains("second.bin") && !text.contains("Selection"), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}
