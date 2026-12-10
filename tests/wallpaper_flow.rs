use mint::fondos::{MediaKind, WallpaperTarget, apply_with};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Default)]
struct FakeDesktop {
    applied: Vec<(MediaKind, PathBuf)>,
}

impl FakeDesktop {
    fn record(&mut self, kind: MediaKind, path: &Path) -> io::Result<()> {
        self.applied.push((kind, path.to_path_buf()));
        Ok(())
    }
}

impl WallpaperTarget for FakeDesktop {
    fn set_image(&mut self, path: &Path) -> io::Result<()> {
        self.record(MediaKind::Image, path)
    }
    fn set_web_image(&mut self, path: &Path) -> io::Result<()> {
        self.record(MediaKind::WebImage, path)
    }
    fn set_video(&mut self, path: &Path) -> io::Result<()> {
        self.record(MediaKind::Video, path)
    }
}

fn fixture_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "mint-wall-e2e-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn selected_wallpaper_files_route_to_the_expected_backend() {
    let dir = fixture_dir();
    let mut desktop = FakeDesktop::default();
    let cases = [
        ("photo.png", MediaKind::Image),
        ("photo.jpg", MediaKind::Image),
        ("photo.JPEG", MediaKind::Image),
        ("photo.bmp", MediaKind::Image),
        ("photo.gif", MediaKind::Image),
        ("photo.tif", MediaKind::Image),
        ("photo.tiff", MediaKind::Image),
        ("photo.webp", MediaKind::WebImage),
        ("scene.MP4", MediaKind::Video),
        ("scene.m4v", MediaKind::Video),
        ("scene.mov", MediaKind::Video),
        ("scene.mkv", MediaKind::Video),
        ("scene.webm", MediaKind::Video),
        ("scene.avi", MediaKind::Video),
        ("scene.wmv", MediaKind::Video),
    ];
    for (name, expected) in cases {
        let path = dir.join(name);
        fs::write(&path, b"fixture").unwrap();
        apply_with(&path, &mut desktop).unwrap();
        assert_eq!(desktop.applied.last(), Some(&(expected, path)));
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unsupported_and_missing_wallpapers_never_reach_the_desktop() {
    let dir = fixture_dir();
    let unsupported = dir.join("music.mp3");
    let missing = dir.join("missing.png");
    fs::write(&unsupported, b"fixture").unwrap();
    let mut desktop = FakeDesktop::default();
    assert_eq!(
        apply_with(&unsupported, &mut desktop).unwrap_err().kind(),
        io::ErrorKind::InvalidInput
    );
    assert_eq!(
        apply_with(&missing, &mut desktop).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    assert!(desktop.applied.is_empty());
    fs::remove_dir_all(dir).unwrap();
}
