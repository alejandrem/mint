use super::*;
use std::{
    fs,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Default)]
struct RecordingTarget {
    events: Vec<&'static str>,
    operation_lock_held: Option<Arc<AtomicBool>>,
}

impl WallpaperTarget for RecordingTarget {
    fn restore_live(&mut self) -> io::Result<()> {
        self.assert_lock_held();
        self.events.push("restore");
        Ok(())
    }

    fn set_image(&mut self, _: &Path) -> io::Result<()> {
        self.assert_lock_held();
        self.events.push("image");
        Ok(())
    }

    fn set_web_image(&mut self, _: &Path) -> io::Result<()> {
        self.assert_lock_held();
        self.events.push("web image");
        Ok(())
    }

    fn set_video(&mut self, _: &Path) -> io::Result<()> {
        self.assert_lock_held();
        self.events.push("video");
        Ok(())
    }
}

impl RecordingTarget {
    fn assert_lock_held(&self) {
        if let Some(held) = &self.operation_lock_held {
            assert!(held.load(Ordering::SeqCst));
        }
    }
}

struct TestStartupLock(Arc<AtomicBool>);

impl Drop for TestStartupLock {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[test]
fn classifies_images_and_videos_case_insensitively() {
    // La detección es por firma: los nombres mezclan mayúsculas a propósito.
    let dir = std::env::temp_dir().join(format!("mint-classify-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let jpeg = dir.join("wall.JpEg");
    fs::write(&jpeg, [0xff, 0xd8, 0xff, 0xe0]).unwrap();
    let mp4 = dir.join("loop.MP4");
    fs::write(&mp4, b"\x00\x00\x00\x18ftypisom").unwrap();
    let webp = dir.join("photo.webp");
    fs::write(&webp, b"RIFF\x00\x00\x00\x00WEBP").unwrap();

    assert!(matches!(media_kind(&jpeg), Ok(MediaKind::Image)));
    assert!(matches!(media_kind(&mp4), Ok(MediaKind::Video)));
    assert!(matches!(media_kind(&webp), Ok(MediaKind::WebImage)));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_unknown_media_types() {
    assert!(media_kind(Path::new("music.mp3")).is_err());
}

#[test]
fn video_operation_lock_covers_restore_and_start_and_is_released_afterward() {
    let file = std::env::temp_dir().join(format!("mint-wallpaper-flow-{}.mp4", std::process::id()));
    fs::write(&file, b"\x00\x00\x00\x18ftypisom").unwrap();
    let held = Arc::new(AtomicBool::new(false));
    let mut target = RecordingTarget {
        operation_lock_held: Some(Arc::clone(&held)),
        ..Default::default()
    };

    apply_with_operation_lock(&file, &mut target, || {
        held.store(true, Ordering::SeqCst);
        Ok(TestStartupLock(Arc::clone(&held)))
    })
    .unwrap();

    assert_eq!(target.events, ["restore", "video"]);
    assert!(!held.load(Ordering::SeqCst));
    fs::remove_file(file).unwrap();
}

#[test]
fn rejected_image_apply_does_not_stop_a_video_that_is_starting() {
    let file = std::env::temp_dir().join(format!("mint-wallpaper-busy-{}.png", std::process::id()));
    fs::write(&file, [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).unwrap();
    let mut target = RecordingTarget::default();

    let error = apply_with_operation_lock(&file, &mut target, || {
        Err::<TestStartupLock, _>(io::Error::new(
            io::ErrorKind::WouldBlock,
            "ya se está realizando otra operación de fondos; inténtalo de nuevo en 10 segundos",
        ))
    })
    .unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
    assert!(error.to_string().contains("10 segundos"));
    assert!(target.events.is_empty());
    fs::remove_file(file).unwrap();
}

#[test]
fn image_apply_is_covered_by_the_same_wallpaper_operation_lock() {
    let file =
        std::env::temp_dir().join(format!("mint-wallpaper-image-{}.png", std::process::id()));
    fs::write(&file, [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).unwrap();
    let held = Arc::new(AtomicBool::new(false));
    let mut target = RecordingTarget {
        operation_lock_held: Some(Arc::clone(&held)),
        ..Default::default()
    };

    apply_with_operation_lock(&file, &mut target, || {
        held.store(true, Ordering::SeqCst);
        Ok(TestStartupLock(Arc::clone(&held)))
    })
    .unwrap();

    assert_eq!(target.events, ["restore", "image"]);
    assert!(!held.load(Ordering::SeqCst));
    fs::remove_file(file).unwrap();
}

#[test]
fn restore_is_covered_by_the_same_wallpaper_operation_lock() {
    let held = Arc::new(AtomicBool::new(false));
    let mut target = RecordingTarget {
        operation_lock_held: Some(Arc::clone(&held)),
        ..Default::default()
    };

    restore_with_operation_lock(&mut target, || {
        held.store(true, Ordering::SeqCst);
        Ok(TestStartupLock(Arc::clone(&held)))
    })
    .unwrap();

    assert_eq!(target.events, ["restore"]);
    assert!(!held.load(Ordering::SeqCst));
}

#[test]
fn rejected_restore_does_not_signal_a_video_that_is_starting() {
    let mut target = RecordingTarget::default();

    let error = restore_with_operation_lock(&mut target, || {
        Err::<TestStartupLock, _>(io::Error::new(
            io::ErrorKind::WouldBlock,
            "ya se está realizando otra operación de fondos; inténtalo de nuevo en 10 segundos",
        ))
    })
    .unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
    assert!(target.events.is_empty());
}
