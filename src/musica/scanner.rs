use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track(pub PathBuf);

#[derive(Clone, Debug, Default)]
pub struct MusicLibrary {
    tracks: Vec<Track>,
    warnings: Vec<String>,
}

impl MusicLibrary {
    pub fn scan(folder: impl AsRef<Path>) -> io::Result<Self> {
        let root = folder.as_ref();
        if root.is_file() {
            if crate::formatos::detect_audio(root).is_none() {
                let ext = crate::formatos::extension_of(root);
                let message = if crate::formatos::is_audio_extension(&ext) {
                    format!("archivo renombrado a {ext}: intenta con otro archivo")
                } else {
                    "archivo no compatible".to_string()
                };
                return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
            }
            return Ok(Self {
                tracks: vec![Track(root.to_path_buf())],
                warnings: Vec::new(),
            });
        }
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "carpeta no encontrada",
            ));
        }
        let mut library = Self::default();
        let mut visited = HashSet::new();
        library.visit(root, &mut visited)?;
        library.tracks.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(library)
    }

    /// Recorre `folder` de forma recursiva. Solo falla si no se puede leer la
    /// carpeta raiz; los problemas en subcarpetas o entradas se guardan como
    /// avisos y el recorrido continua. Cada carpeta se visita una sola vez
    /// (por su ruta canonica), asi que los ciclos de symlinks o junctions no
    /// provocan recursion infinita.
    fn visit(&mut self, folder: &Path, visited: &mut HashSet<PathBuf>) -> io::Result<()> {
        if !visited.insert(fs::canonicalize(folder)?) {
            return Ok(());
        }
        for entry in fs::read_dir(folder)? {
            let path = match entry {
                Ok(entry) => entry.path(),
                Err(error) => {
                    self.warn(folder, &error);
                    continue;
                }
            };
            if path.is_dir() {
                if let Err(error) = self.visit(&path, visited) {
                    self.warn(&path, &error);
                }
            } else if Self::is_audio(&path) {
                self.tracks.push(Track(path));
            }
        }
        Ok(())
    }

    fn warn(&mut self, path: &Path, error: &io::Error) {
        self.warnings
            .push(format!("se omitio {}: {error}", path.display()));
    }

    fn is_audio(path: &Path) -> bool {
        // La firma manda: un texto renombrado a .mp3 no cuenta como audio
        // y se ignora en el escaneo; un audio válido con otra extensión sí.
        crate::formatos::detect_audio(path).is_some()
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }
    pub fn into_tracks(self) -> Vec<Track> {
        self.tracks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

    fn fixture() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "mint-music-{}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(path.join("nested")).unwrap();
        fs::write(path.join("song.MP3"), b"ID3\x04\x00\x00\x00\x00\x00\x00").unwrap();
        fs::write(path.join("nested/voice.wav"), b"RIFF\x24\x00\x00\x00WAVE").unwrap();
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

    #[test]
    fn a_clean_scan_has_no_warnings() {
        let path = fixture();
        assert!(MusicLibrary::scan(&path).unwrap().warnings().is_empty());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn visiting_the_same_folder_twice_does_not_duplicate_tracks() {
        let path = fixture();
        let mut library = MusicLibrary::default();
        let mut visited = HashSet::new();
        library.visit(&path, &mut visited).unwrap();
        library.visit(&path, &mut visited).unwrap();
        assert_eq!(library.tracks().len(), 2);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn text_renamed_to_mp3_is_ignored_in_folder_scan() {
        let path = fixture();
        fs::write(path.join("fake.mp3"), b"esto es texto, no mp3").unwrap();
        let library = MusicLibrary::scan(&path).unwrap();
        assert_eq!(library.tracks().len(), 2);
        assert!(library.tracks().iter().all(|t| !t.0.ends_with("fake.mp3")));
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn text_renamed_to_mp3_as_single_file_reports_renamed() {
        let path = fixture().join("nested");
        let fake = path.join("fake.mp3");
        fs::write(&fake, b"esto es texto, no mp3").unwrap();
        let error = MusicLibrary::scan(&fake).unwrap_err();
        assert!(
            error.to_string().contains("renombrado a mp3"),
            "error inesperado: {error}"
        );
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn valid_audio_with_wrong_extension_is_detected_by_signature() {
        let path = fixture();
        fs::write(
            path.join("song-copy.txt"),
            b"ID3\x04\x00\x00\x00\x00\x00\x00",
        )
        .unwrap();
        let library = MusicLibrary::scan(&path).unwrap();
        assert!(
            library
                .tracks()
                .iter()
                .any(|t| t.0.ends_with("song-copy.txt"))
        );
        fs::remove_dir_all(path).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn symlink_loops_do_not_recurse_forever() {
        let path = fixture();
        std::os::unix::fs::symlink(&path, path.join("nested/loop")).unwrap();
        let library = MusicLibrary::scan(&path).unwrap();
        assert_eq!(library.tracks().len(), 2);
        fs::remove_dir_all(path).unwrap();
    }
}
