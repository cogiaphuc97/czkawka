//! Playing a music file for the user: one file at a time, play and stop.
//!
//! The sink comes from `rodio`; the view creates it from an output stream, so a machine without
//! an output device reports an error and the view shows it.

use std::path::{Path, PathBuf};

use rodio::Sink;

/// What plays now.
#[derive(Debug, Default)]
pub struct Transport {
    sink: Option<Sink>,
    playing: Option<PathBuf>,
    /// Why there is no sink, when the machine has no output.
    error: Option<String>,
}

impl Transport {
    /// A transport that plays through `sink`.
    #[must_use]
    pub fn with_sink(sink: Sink) -> Self {
        Self { sink: Some(sink), playing: None, error: None }
    }

    /// A transport without an output; every play reports the reason.
    #[must_use]
    pub fn silent(reason: impl Into<String>) -> Self {
        Self { sink: None, playing: None, error: Some(reason.into()) }
    }

    /// Stops the current file and plays `path`. The file that was playing, if any, is forgotten.
    pub fn play(&mut self, path: &Path) -> Result<(), String> {
        self.stop();
        let sink = self.sink.as_ref().ok_or_else(|| self.error.clone().unwrap_or_default())?;
        let file = std::fs::File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
        // A decoder that panics on a damaged file becomes an error, not a crash.
        let probed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rodio::Decoder::try_from(std::io::BufReader::new(file))));
        let source = match probed {
            Ok(Ok(source)) => source,
            Ok(Err(error)) => return Err(format!("{} cannot be played: {error}", path.display())),
            Err(_) => return Err(format!("{} cannot be played: its decoder panicked", path.display())),
        };
        sink.append(source);
        self.playing = Some(path.to_path_buf());
        Ok(())
    }

    /// Stops the current file.
    pub fn stop(&mut self) {
        if let Some(sink) = &self.sink {
            sink.stop();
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
    use super::*;
    use std::io::Write as _;

    /// A sink that is not attached to an output device; it still counts what it is given.
    fn idle_transport() -> Transport {
        Transport::with_sink(Sink::new_idle())
    }

    fn wav(root: &Path, name: &str) -> PathBuf {
        std::fs::create_dir_all(root).unwrap();
        let path = root.join(name);
        let data: Vec<u8> = (0..44100_u32).flat_map(|n| (n % 256) as i16.to_le_bytes()).collect();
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
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(&bytes).unwrap();
        drop(file);
        path
    }

    fn temp_root(name: &str) -> PathBuf {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target").join(format!("czkawka_gpui_audio_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    #[test]
    fn play_puts_the_file_in_the_sink_and_stop_takes_it_out() {
        let root = temp_root("play");
        let path = wav(&root, "one.wav");
        let mut transport = idle_transport();

        transport.play(&path).unwrap();

        assert_eq!(transport.playing(), Some(path.as_path()));
        let queued = transport.sink.as_ref().map(|sink| sink.len()).unwrap_or(0);
        assert_eq!(queued, 1, "the sink holds the playing file");

        transport.stop();

        assert_eq!(transport.playing(), None);
        let queued = transport.sink.as_ref().map(|sink| sink.len()).unwrap_or(0);
        assert_eq!(queued, 0, "stop empties the sink");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn playing_a_second_file_replaces_the_first() {
        let root = temp_root("replace");
        let first = wav(&root, "first.wav");
        let second = wav(&root, "second.wav");
        let mut transport = idle_transport();

        transport.play(&first).unwrap();
        transport.play(&second).unwrap();

        assert_eq!(transport.playing(), Some(second.as_path()));
        let queued = transport.sink.as_ref().map(|sink| sink.len()).unwrap_or(0);
        assert_eq!(queued, 1, "only the second file is in the sink");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_an_error_and_nothing_plays() {
        let mut transport = idle_transport();

        let error = transport.play(Path::new("/nonexistent/song.mp3"));

        assert!(error.is_err());
        assert_eq!(transport.playing(), None);
    }

    #[test]
    fn a_transport_without_an_output_reports_why() {
        let root = temp_root("silent");
        let path = wav(&root, "one.wav");
        let mut transport = Transport::silent("No output device");

        let error = transport.play(&path).unwrap_err();

        assert_eq!(error, "No output device");
        assert_eq!(transport.playing(), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
