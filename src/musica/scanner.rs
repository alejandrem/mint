use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track(pub PathBuf);

#[derive(Clone, Debug, Default)]
pub struct MusicLibrary {
    tracks: Vec<Track>,
}

impl MusicLibrary {
    pub fn scan(folder: impl AsRef<Path>) -> io::Result<Self> {
        let root = folder.as_ref();
        if root.is_file() {
            if !Self::is_audio(root) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "archivo no compatible",
                ));
            }
            return Ok(Self {
                tracks: vec![Track(root.to_path_buf())],
            });
        }
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "carpeta no encontrada",
            ));
        }
        let mut tracks = Vec::new();
        Self::visit(root, &mut tracks)?;
        tracks.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(Self { tracks })
    }

    fn visit(folder: &Path, tracks: &mut Vec<Track>) -> io::Result<()> {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.is_dir() {
                Self::visit(&path, tracks)?;
            } else if Self::is_audio(&path) {
                tracks.push(Track(path));
            }
        }
        Ok(())
    }

    fn is_audio(path: &Path) -> bool {
        path.extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| {
                ["mp3", "wav", "ogg", "flac", "aiff", "aif", "m4a"]
                    .iter()
                    .any(|known| ext.eq_ignore_ascii_case(known.trim()))
            })
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }
    pub fn into_tracks(self) -> Vec<Track> {
        self.tracks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "mint-music-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(path.join("nested")).unwrap();
        fs::write(path.join("song.MP3"), []).unwrap();
        fs::write(path.join("nested/voice.wav"), []).unwrap();
        fs::write(path.join("notes.txt"), []).unwrap();
        path
    }

    #[test]
    fn scans_supported_audio_recursively() {
        let path = fixture();
        let library = MusicLibrary::scan(&path).unwrap();
        assert_eq!(library.tracks().len(), 2);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn missing_folder_returns_error() {
        assert!(MusicLibrary::scan("this-folder-does-not-exist").is_err());
    }

    #[test]
    fn accepts_a_single_audio_file() {
        let path = fixture().join("song.MP3");
        let library = MusicLibrary::scan(&path).unwrap();
        assert_eq!(library.tracks(), &[Track(path.clone())]);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn into_tracks_returns_scanned_items() {
        let path = fixture();
        assert_eq!(MusicLibrary::scan(&path).unwrap().into_tracks().len(), 2);
        fs::remove_dir_all(path).unwrap();
    }
}
