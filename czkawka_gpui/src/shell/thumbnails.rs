//! Small previews of image files, decoded off the UI thread and kept by path.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::RenderImage;

/// The edge of a thumbnail in pixels.
pub const THUMBNAIL_SIZE: u32 = 64;
/// The most thumbnails kept; older ones are dropped.
const KEPT: usize = 4000;

/// What the table knows about the thumbnail of one file.
#[derive(Clone)]
pub enum Thumb {
    /// The image is ready to draw.
    Ready(Arc<RenderImage>),
    /// The file is being decoded; the cell shows a placeholder.
    Loading,
}

/// The largest file that is opened for a thumbnail.
const MAX_FILE_BYTES: u64 = 500 << 20;
/// The largest image, in pixels per side, that is decoded.
const MAX_SIDE: u32 = 1 << 14;
/// The most memory one decode may take.
const MAX_ALLOC: u64 = 256 << 20;
/// The most decodes running at the same time.
const MAX_IN_FLIGHT: usize = 8;

/// Decodes a file and scales it into a thumbnail. Files from the disk are not trusted: the
/// size is capped, the decoder gets memory limits, and a panic inside it becomes an error.
pub fn decode_sized(path: &Path, side: u32) -> Result<image::RgbaImage, String> {
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    if file.metadata().map_err(|error| error.to_string())?.len() > MAX_FILE_BYTES {
        return Err(format!("{} is larger than {} bytes", path.display(), MAX_FILE_BYTES));
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut reader = image::ImageReader::new(std::io::BufReader::new(file))
            .with_guessed_format()
            .map_err(|error| error.to_string())?;
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(MAX_ALLOC);
        limits.max_image_width = Some(MAX_SIDE);
        limits.max_image_height = Some(MAX_SIDE);
        reader.limits(limits);
        let image = reader.decode().map_err(|error| error.to_string())?;
        if image.width() == 0 || image.height() == 0 {
            return Err("the image has no pixels".to_string());
        }
        // `thumbnail` enlarges small images; only images larger than the side are scaled.
        let scaled = if image.width() > side || image.height() > side {
            image.thumbnail(side, side)
        } else {
            image
        };
        Ok(scaled.to_rgba8())
    }));
    result.unwrap_or_else(|_| Err("the image decoder panicked".to_string()))
}

/// Decodes a file into a thumbnail: see [`decode_sized`].
pub fn decode(path: &Path) -> Result<image::RgbaImage, String> {
    decode_sized(path, THUMBNAIL_SIZE)
}

/// Makes the decoded pixels drawable.
#[must_use]
pub fn render_image(pixels: image::RgbaImage) -> Arc<RenderImage> {
    Arc::new(RenderImage::new([image::Frame::new(pixels)]))
}

/// The thumbnails of one table, by file path.
#[derive(Default)]
pub struct Thumbnails {
    images: HashMap<PathBuf, Arc<RenderImage>>,
    /// The stored paths, oldest first.
    order: std::collections::VecDeque<PathBuf>,
    loading: HashSet<PathBuf>,
}

impl Thumbnails {
    /// Whether the file is being decoded.
    #[must_use]
    pub fn is_loading(&self, path: &Path) -> bool {
        self.loading.contains(path)
    }

    /// How many decodes run now.
    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.loading.len()
    }

    /// Notes that the file is being decoded. `false` when too many decodes run already; the
    /// cell asks again later.
    pub fn mark_loading(&mut self, path: PathBuf) -> bool {
        if self.loading.len() >= MAX_IN_FLIGHT {
            return false;
        }
        self.loading.insert(path);
        true
    }

    /// The thumbnail of a file, when it was decoded already.
    #[must_use]
    pub fn get(&self, path: &Path) -> Option<Arc<RenderImage>> {
        self.images.get(path).cloned()
    }

    /// Keeps a decoded thumbnail, or an empty image for a file that could not be decoded so it
    /// is not tried again.
    pub fn store(&mut self, path: PathBuf, decoded: Result<image::RgbaImage, String>) {
        if let Err(error) = &decoded {
            log::warn!("{} has no thumbnail: {error}", path.display());
        }
        let image = match decoded {
            Ok(pixels) => render_image(pixels),
            Err(_) => render_image(image::RgbaImage::new(1, 1)),
        };
        // Keep the newest thumbnails: the oldest ones go first.
        while self.images.len() >= KEPT {
            let Some(oldest) = self.order.front().cloned() else {
                break;
            };
            self.images.remove(&oldest);
            self.order.pop_front();
        }
        self.order.push_back(path.clone());
        self.loading.remove(&path);
        self.images.insert(path, image);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str) -> PathBuf {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../target")
            .join(format!("czkawka_gpui_thumb_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn a_decoded_thumbnail_fits_the_edge_and_keeps_its_corners() {
        let root = tree("decode");
        let source = root.join("wide.png");
        image::RgbImage::from_fn(200, 100, |x, _| image::Rgb([x as u8, 200, 40])).save(&source).unwrap();

        let thumbnail = decode(&source).unwrap();

        assert_eq!((thumbnail.width(), thumbnail.height()), (64, 32), "a wide image keeps its proportions");
        let corner = thumbnail.get_pixel(0, 0).0;
        assert_eq!(&corner[1..], [200, 40, 255], "the left corner keeps its color, give or take the resampled red");
        assert!(corner[0] < 8, "red is close to zero: {corner:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_that_is_no_image_is_reported_not_decoded() {
        let root = tree("broken");
        let source = root.join("notes.png");
        std::fs::write(&source, b"not an image").unwrap();

        assert!(!decode(&source).unwrap_err().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_thumbnail_is_loading_until_it_is_stored_then_ready() {
        let mut thumbnails = Thumbnails::default();
        let path = PathBuf::from("/music/cover.png");

        assert_eq!(thumbnails.get(&path), None);
        thumbnails.mark_loading(path.clone());
        assert!(thumbnails.is_loading(&path), "the cell shows the loading state meanwhile");
        assert_eq!(thumbnails.in_flight(), 1);

        thumbnails.store(path.clone(), Ok(image::RgbaImage::new(4, 4)));

        assert!(!thumbnails.is_loading(&path));
        assert!(thumbnails.get(&path).is_some(), "the cell shows the image");
    }

    #[test]
    fn a_file_without_a_thumbnail_is_stored_as_tried() {
        let mut thumbnails = Thumbnails::default();
        let path = PathBuf::from("/music/cover.png");
        thumbnails.mark_loading(path.clone());

        thumbnails.store(path.clone(), Err("broken".into()));

        assert!(!thumbnails.is_loading(&path));
        assert!(thumbnails.get(&path).is_some(), "it is not decoded again");
    }

    #[test]
    fn at_most_eight_decodes_run_at_the_same_time() {
        let mut thumbnails = Thumbnails::default();
        for index in 0..8 {
            assert!(thumbnails.mark_loading(PathBuf::from(format!("/a/{index}.png"))));
        }

        assert!(!thumbnails.mark_loading(PathBuf::from("/a/ninth.png")), "the ninth waits");
    }

    #[test]
    fn the_oldest_thumbnails_are_dropped_first() {
        let mut thumbnails = Thumbnails::default();
        thumbnails.images.clear();
        for index in 0..KEPT {
            thumbnails.store(PathBuf::from(format!("/a/{index}.png")), Ok(image::RgbaImage::new(2, 2)));
        }

        thumbnails.store(PathBuf::from("/a/new.png"), Ok(image::RgbaImage::new(2, 2)));

        assert_eq!(thumbnails.images.len(), KEPT);
        assert_eq!(thumbnails.get(Path::new("/a/0.png")), None, "the oldest is dropped");
        assert!(thumbnails.get(Path::new("/a/new.png")).is_some(), "the newest stays");
    }
}
