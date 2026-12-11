use mint::fondos::{MediaKind, WallpaperTarget, apply_with};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    Restore,
    Image(PathBuf),
    WebImage(PathBuf),
    Video(PathBuf),
}

#[derive(Default)]
pub struct FakeDesktop {
    pub operations: Vec<Operation>,
    pub fail_restore: bool,
    pub live_video: bool,
}

impl FakeDesktop {
    pub fn record(&mut self, operation: Operation) -> io::Result<()> {
        self.operations.push(operation);
        Ok(())
    }

    pub fn fixture_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mint-wall-e2e-{}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }
}

impl WallpaperTarget for FakeDesktop {
    fn restore_live(&mut self) -> io::Result<()> {
        self.record(Operation::Restore)?;
        if self.fail_restore {
            return Err(io::Error::other("restore failed"));
        }
        self.live_video = false;
        Ok(())
    }
    fn set_image(&mut self, path: &Path) -> io::Result<()> {
        self.record(Operation::Image(path.into()))
    }
    fn set_web_image(&mut self, path: &Path) -> io::Result<()> {
        self.record(Operation::WebImage(path.into()))
    }
    fn set_video(&mut self, path: &Path) -> io::Result<()> {
        self.live_video = true;
        self.record(Operation::Video(path.into()))
    }
}

/// Cabecera mínima con la firma real de cada formato: desde la issue #15
/// la detección es por firma, así que un dummy de texto ya no pasa.
pub fn fixture_bytes(name: &str) -> Vec<u8> {
    let lower = name.to_lowercase();
    if lower.ends_with(".png") {
        vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        vec![0xff, 0xd8, 0xff, 0xe0]
    } else if lower.ends_with(".bmp") {
        b"BMxxxx".to_vec()
    } else if lower.ends_with(".gif") {
        b"GIF89a".to_vec()
    } else if lower.ends_with(".tif") || lower.ends_with(".tiff") {
        vec![0x49, 0x49, 0x2a, 0x00]
    } else if lower.ends_with(".webp") {
        b"RIFF\x00\x00\x00\x00WEBP".to_vec()
    } else if lower.ends_with(".mov") {
        b"\x00\x00\x00\x14ftypqt  ".to_vec()
    } else if lower.ends_with(".mp4") || lower.ends_with(".m4v") {
        b"\x00\x00\x00\x18ftypisom".to_vec()
    } else if lower.ends_with(".webm") {
        let mut bytes = vec![0x1a, 0x45, 0xdf, 0xa3];
        bytes.extend_from_slice(b"....webm");
        bytes
    } else if lower.ends_with(".avi") {
        b"RIFF\x00\x00\x00\x00AVI ".to_vec()
    } else if lower.ends_with(".wmv") {
        vec![
            0x30, 0x26, 0xb2, 0x75, 0x8e, 0x66, 0xcf, 0x11, 0xa6, 0xd9, 0x00, 0xaa, 0x00, 0x62,
            0xce, 0x6c,
        ]
    } else {
        b"fixture".to_vec()
    }
}

#[test]
fn all_supported_formats_route_to_their_backend() {
    let dir = FakeDesktop::fixture_dir();
    let mut desktop = FakeDesktop::default();
    let cases = [
        ("a.png", MediaKind::Image),
        ("a.jpg", MediaKind::Image),
        ("a.jpeg", MediaKind::Image),
        ("a.bmp", MediaKind::Image),
        ("a.gif", MediaKind::Image),
        ("a.tif", MediaKind::Image),
        ("a.tiff", MediaKind::Image),
        ("a.webp", MediaKind::WebImage),
        ("a.mp4", MediaKind::Video),
        ("a.m4v", MediaKind::Video),
        ("a.mov", MediaKind::Video),
        ("a.webm", MediaKind::Video),
        ("a.avi", MediaKind::Video),
        ("a.wmv", MediaKind::Video),
    ];
    for (name, kind) in cases {
        let file = dir.join(name);
        fs::write(&file, fixture_bytes(name)).unwrap();
        apply_with(&file, &mut desktop).unwrap();
        let expected = match kind {
            MediaKind::Image => vec![Operation::Restore, Operation::Image(file)],
            MediaKind::WebImage => vec![Operation::Restore, Operation::WebImage(file)],
            MediaKind::Video => vec![Operation::Restore, Operation::Video(file)],
        };
        assert!(desktop.operations.ends_with(&expected));
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn mkv_is_no_longer_supported() {
    let dir = FakeDesktop::fixture_dir();
    let file = dir.join("a.mkv");
    fs::write(&file, b"fixture").unwrap();
    let mut desktop = FakeDesktop::default();

    let result = apply_with(&file, &mut desktop);

    assert!(result.is_err(), "mkv debe rechazarse: {result:?}");
    assert!(
        desktop.operations.is_empty(),
        "mkv rechazado no debe tocar el escritorio: {:?}",
        desktop.operations
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn relative_paths_reach_the_backend_as_absolute_paths() {
    let name = format!("mint-relative-{}.png", std::process::id());
    fs::write(&name, fixture_bytes(&name)).unwrap();
    let mut desktop = FakeDesktop::default();
    let result = apply_with(&name, &mut desktop);
    fs::remove_file(&name).unwrap();
    result.unwrap();
    let expected = std::env::current_dir().unwrap().join(&name);
    assert_eq!(
        desktop.operations,
        vec![Operation::Restore, Operation::Image(expected)]
    );
}

#[test]
fn unsupported_or_missing_file_never_reaches_the_backend() {
    let dir = FakeDesktop::fixture_dir();
    let unknown = dir.join("music.mp3");
    fs::write(&unknown, b"fixture").unwrap();
    let missing = dir.join("missing.png");
    let mut desktop = FakeDesktop::default();
    assert_eq!(
        apply_with(&unknown, &mut desktop).unwrap_err().kind(),
        io::ErrorKind::InvalidInput
    );
    assert_eq!(
        apply_with(&missing, &mut desktop).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    assert!(desktop.operations.is_empty());
    fs::remove_dir_all(dir).unwrap();
}
