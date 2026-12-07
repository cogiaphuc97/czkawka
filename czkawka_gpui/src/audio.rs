//! Playing a music file for the user: one file at a time, play and stop.
//!
//! The sink comes from `rodio`; the view creates it from an output stream, so a machine without
//! an output device reports an error and the view shows it.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
#[cfg(test)]
use std::sync::Arc;
#[cfg(test)]
use std::sync::Mutex;

use rodio::Player;

/// Reads and decodes a music file. A decoder that panics on a damaged file becomes an error.
fn load(path: &Path) -> Result<rodio::Decoder<BufReader<File>>, String> {
    let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let probed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rodio::Decoder::try_from(BufReader::new(file))));
    match probed {
        Ok(Ok(source)) => Ok(source),
        Ok(Err(error)) => Err(format!("{} cannot be played: {error}", path.display())),
        Err(_) => Err(format!("{} cannot be played: its decoder panicked", path.display())),
    }
}

/// Where a file goes when it plays.
pub trait Output: Send {
    /// Plays a decoded file.
    fn start(&self, source: rodio::Decoder<BufReader<File>>);
    /// Stops what plays.
    fn stop(&self);
}

/// An output that keeps the decoded samples instead of playing them.
#[cfg(test)]
struct CollectingOutput(Mutex<Vec<Vec<f32>>>);

#[cfg(test)]
impl Output for CollectingOutput {
    fn start(&self, source: rodio::Decoder<BufReader<File>>) {
        let samples: Vec<f32> = source.collect();
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(samples);
    }

    fn stop(&self) {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clear();
    }
}

/// An output that plays through the machine's speakers.
struct SpeakerOutput {
    player: Player,
    /// Keeps the device open while the output lives.
    _sink: rodio::MixerDeviceSink,
}

impl Output for SpeakerOutput {
    fn start(&self, source: rodio::Decoder<BufReader<File>>) {
        self.player.append(source);
    }

    fn stop(&self) {
        self.player.stop();
    }
}

impl SpeakerOutput {
    /// The speakers of this machine, or the reason there are none.
    fn open() -> Result<Self, String> {
        let sink = rodio::DeviceSinkBuilder::open_default_sink().map_err(|error| error.to_string())?;
        let player = Player::connect_new(sink.mixer());
        Ok(Self { player, _sink: sink })
    }
}

/// Plays one music file at a time.
#[derive(Default)]
pub struct Transport {
    output: Option<Box<dyn Output>>,
    playing: Option<PathBuf>,
    /// Why there is no output.
    error: Option<String>,
}

impl Transport {
    /// Plays through the machine's speakers.
    pub fn open() -> Self {
        match SpeakerOutput::open() {
            Ok(output) => Self::with_output(Box::new(output)),
            Err(error) => Self::silent(error),
        }
    }

    /// An output that cannot play; every play reports `reason`.
    pub fn silent(reason: impl Into<String>) -> Self {
        Self {
            output: None,
            playing: None,
            error: Some(reason.into()),
        }
    }

    fn with_output(output: Box<dyn Output>) -> Self {
        Self {
            output: Some(output),
            playing: None,
            error: None,
        }
    }

    /// Stops the current file and plays `path`.
    pub fn play(&mut self, path: &Path) -> Result<(), String> {
        let source = load(path)?;
        self.stop();
        let Some(output) = &self.output else {
            return Err(self.error.clone().unwrap_or_default());
        };
        output.start(source);
        self.playing = Some(path.to_path_buf());
        Ok(())
    }

    /// Stops the current file.
    pub fn stop(&mut self) {
        if let Some(output) = &self.output {
            output.stop();
        }
        self.playing = None;
    }

    /// The file that plays now.
    #[must_use]
    pub fn playing(&self) -> Option<&Path> {
        self.playing.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    fn wav(root: &Path, name: &str, value: i16) -> PathBuf {
        std::fs::create_dir_all(root).unwrap();
        let path = root.join(name);
        let data: Vec<u8> = (0..44100_u32).flat_map(|n| (value.wrapping_add((n % 100) as i16)).to_le_bytes()).collect();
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
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn temp_root(name: &str) -> PathBuf {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../target")
            .join(format!("czkawka_gpui_audio_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    /// A transport whose output counts what it was told to play and to stop.
    fn counting() -> (Transport, Arc<(Mutex<usize>, Mutex<usize>)>) {
        struct Counting(Arc<(Mutex<usize>, Mutex<usize>)>);
        impl Output for Counting {
            fn start(&self, _: rodio::Decoder<BufReader<File>>) {
                *self.0.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) += 1;
            }
            fn stop(&self) {
                *self.0.1.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) += 1;
            }
        }
        let counts = Arc::new((Mutex::new(0), Mutex::new(0)));
        let output = Counting(Arc::clone(&counts));
        (Transport::with_output(Box::new(output)), counts)
    }

    #[test]
    fn play_starts_the_file_and_stop_stops_it() {
        let root = temp_root("play");
        let path = wav(&root, "one.wav", 100);
        let (mut transport, counts) = counting();

        transport.play(&path).unwrap();

        assert_eq!(transport.playing(), Some(path.as_path()));
        assert_eq!(*counts.0.lock().unwrap(), 1, "the file was started once");
        assert_eq!(*counts.1.lock().unwrap(), 1, "the file before it was stopped");

        transport.stop();

        assert_eq!(transport.playing(), None);
        assert_eq!(*counts.1.lock().unwrap(), 2, "stop reached the output");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn playing_a_second_file_replaces_the_first() {
        let root = temp_root("replace");
        let first = wav(&root, "first.wav", 100);
        let second = wav(&root, "second.wav", 200);
        let (mut transport, counts) = counting();

        transport.play(&first).unwrap();
        transport.play(&second).unwrap();

        assert_eq!(transport.playing(), Some(second.as_path()));
        assert_eq!(*counts.0.lock().unwrap(), 2, "two files were started");
        assert_eq!(*counts.1.lock().unwrap(), 2, "the first was stopped before the second started");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_that_cannot_be_played_keeps_the_current_file() {
        let root = temp_root("keep");
        let good = wav(&root, "good.wav", 100);
        let (mut transport, _) = counting();
        transport.play(&good).unwrap();

        let error = transport.play(Path::new("/nonexistent/song.mp3")).unwrap_err();

        assert!(error.contains("/nonexistent/song.mp3"), "{error}");
        assert_eq!(transport.playing(), Some(good.as_path()), "a failed play does not cut the current file");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_that_is_no_audio_is_an_error() {
        let root = temp_root("broken");
        let path = root.join("song.mp3");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&path, b"not an audio file").unwrap();

        let Err(error) = load(&path) else {
            panic!("a text file must not decode as audio");
        };

        assert!(error.contains("cannot be played"), "{error}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_decoded_file_holds_its_samples() {
        let root = temp_root("decode");
        let path = wav(&root, "one.wav", 100);
        let output = CollectingOutput(Mutex::new(Vec::new()));

        output.start(load(&path).unwrap());

        let stored = output.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].len(), 44100, "every sample of the file was decoded");
        assert!((stored[0][0] - 100.0 / 32768.0).abs() < 1e-6, "the first sample is the first value of the file");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_transport_without_an_output_reports_why() {
        let root = temp_root("silent");
        let path = wav(&root, "one.wav", 100);
        let mut transport = Transport::silent("No output device");

        assert_eq!(transport.play(&path).unwrap_err(), "No output device");
        assert_eq!(transport.playing(), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
