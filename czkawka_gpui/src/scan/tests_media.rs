//! Tests of the media tools against the counts `czkawka_cli` reports for the same tree.
//! Run with `cargo test -p czkawka_gpui`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex as StdMutex;
use std::time::Duration;

use crate::scan::{ScanData, ScanOutcome, media_tools};
use crate::settings::model::SettingsCustom;
use crate::shared_models::SharedModels;
use crate::tabs::ActiveTab;

static SCAN_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The pixel noise of `gen_media_tree.py`: `state = state * 1103515245 + 12345 mod 2^31`.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> u8 {
        self.0 = (self.0.wrapping_mul(1_103_515_245).wrapping_add(12_345)) % 2_147_483_648;
        ((self.0 >> 16) & 255) as u8
    }
}

/// Writes the image tree of `gen_media_tree.py`: for each of 8 groups an original, an identical
/// copy, a copy with one changed pixel, and a different image.
fn write_image_tree(root: &Path) {
    let mut noise = Noise(12_345);
    let base: Vec<[u8; 3]> = (0..96 * 96).map(|_| [noise.next(), noise.next(), noise.next()]).collect();
    let save = |name: &str, pixels: &[[u8; 3]]| {
        let image = image::RgbImage::from_fn(96, 96, |x, y| image::Rgb(pixels[y as usize * 96 + x as usize]));
        std::fs::create_dir_all(root).unwrap();
        image.save(root.join(name)).unwrap();
    };
    for group in 0..8_u8 {
        let index = 10 * 96 + 10;
        let mut changed = base.clone();
        changed[index] = [1, 2, 3];
        let other: Vec<[u8; 3]> = base.iter().map(|[r, g, b]| [r.wrapping_add(group), g.wrapping_add(group), *b]).collect();
        save(&format!("orig-{group}.png"), &base);
        save(&format!("copy-{group}-a.png"), &base);
        save(&format!("copy-{group}-b.png"), &changed);
        save(&format!("other-{group}.png"), &other);
    }
}

/// Writes one WAV file with a tone and a little noise, the way `gen_media_tree.py` does.
fn write_wav(path: &Path, frequency: f64, seed: usize) {
    let samples: Vec<i16> = (0..44100 * 2)
        .map(|n| {
            let value = 8000.0 * (2.0 * std::f64::consts::PI * frequency * f64::from(n as u32) / 44100.0).sin() + ((n * seed) as isize % 401 - 200) as f64;
            value.clamp(-32768.0, 32767.0) as i16
        })
        .collect();
    let data: Vec<u8> = samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();
    let mut bytes = b"RIFF".to_vec();
    bytes.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&44100u32.to_le_bytes());
    bytes.extend_from_slice(&88200u32.to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&data);
    std::fs::write(path, bytes).unwrap();
}

fn tree_root(name: &str) -> PathBuf {
    super::tests::set_config_path_once();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../target")
        .join(format!("czkawka_gpui_media_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    root
}

fn settings_for(root: &Path) -> SettingsCustom {
    SettingsCustom {
        included_paths: vec![root.to_path_buf()],
        use_cache: false,
        ..SettingsCustom::default()
    }
}

fn spawn(tab: ActiveTab, settings: SettingsCustom) -> crossbeam_channel::Receiver<ScanOutcome> {
    let (progress_sender, progress_receiver) = crossbeam_channel::unbounded();
    let data = ScanData {
        progress_sender,
        progress_receiver,
        stop_flag: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        custom_settings: settings,
        shared_models: Arc::new(StdMutex::new(SharedModels::new())),
    };
    match tab {
        ActiveTab::SimilarImages => media_tools::spawn_similar_images(data),
        ActiveTab::SimilarVideos => media_tools::spawn_similar_videos(data),
        ActiveTab::SimilarMusic => media_tools::spawn_same_music(data),
        other => panic!("{other:?} is not a media tool"),
    }
}

fn run(tab: ActiveTab, settings: SettingsCustom) -> ScanOutcome {
    spawn(tab, settings).recv_timeout(Duration::from_secs(180)).expect("the scan did not finish in time")
}

fn item_count(outcome: &ScanOutcome) -> usize {
    outcome.rows.iter().filter(|row| !row.is_header()).count()
}

#[test]
fn similar_images_match_the_cli_listing() {
    let _guard = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree_root("images");
    let images = root.join("img");
    write_image_tree(&images);

    let outcome = run(ActiveTab::SimilarImages, settings_for(&images));

    assert!(outcome.critical.is_none(), "{:?}", outcome.critical);
    // `czkawka_cli image -d <tree> -H -z Lanczos3 -s 10 -c 16 -g mean` (the preset's hash
    // settings) lists one group of 25 files.
    assert_eq!(item_count(&outcome), 25, "files in groups");
    assert_eq!(outcome.groups, 1, "groups");
    assert_eq!(outcome.rows.iter().filter(|row| row.is_header()).count(), 1, "one header per group");
    assert!(!outcome.summary.is_empty(), "{}", outcome.summary);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn same_music_on_untagged_wavs_finds_nothing_like_the_cli() {
    let _guard = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree_root("music");
    std::fs::create_dir_all(root.join("music")).unwrap();
    for group in 0..6 {
        write_wav(&root.join("music").join(format!("song-{group}-a.wav")), 440.0, 3);
        write_wav(&root.join("music").join(format!("song-{group}-b.wav")), 440.0, 11);
        write_wav(&root.join("music").join(format!("diff-{group}.wav")), 330.0, 5);
    }

    let outcome = run(ActiveTab::SimilarMusic, settings_for(&root.join("music")));

    // `czkawka_cli music -d <tree> -s TAGS` and `-s CONTENT` both report 0 files.
    assert!(outcome.critical.is_none(), "{:?}", outcome.critical);
    assert_eq!(item_count(&outcome), 0);
    assert_eq!(outcome.groups, 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn similar_videos_without_ffmpeg_report_it_as_an_error() {
    let _guard = SCAN_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = tree_root("videos");
    std::fs::create_dir_all(&root).unwrap();

    let outcome = run(ActiveTab::SimilarVideos, settings_for(&root));

    // `czkawka_cli video -d <tree>` stops with "Missing programs: ffmpeg, ffprobe" here.
    let critical = outcome.critical.unwrap_or_default();
    assert!(critical.contains("ffmpeg"), "{critical}");
    assert!(outcome.rows.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}
