use super::flow::{FakeDesktop, Operation};
use mint::fondos::{apply_with, restore_with};
use std::{fs, path::PathBuf};

#[test]
fn video_replacement_image_webp_and_restore_follow_full_lifecycle() {
    let dir = FakeDesktop::fixture_dir();
    let video_a = file(&dir, "a.mp4");
    let video_b = file(&dir, "b.mp4");
    let image = file(&dir, "still.png");
    let webp = file(&dir, "still.webp");
    let mut desktop = FakeDesktop::default();

    for path in [&video_a, &video_b, &image, &webp] {
        apply_with(path, &mut desktop).unwrap();
    }
    assert!(!desktop.live_video);
    restore_with(&mut desktop).unwrap();

    assert_eq!(
        desktop.operations,
        vec![
            Operation::Restore,
            Operation::Video(video_a),
            Operation::Restore,
            Operation::Video(video_b),
            Operation::Restore,
            Operation::Image(image),
            Operation::Restore,
            Operation::WebImage(webp),
            Operation::Restore,
        ]
    );
    assert!(!desktop.live_video);
    fs::remove_dir_all(dir).unwrap();
}

fn file(dir: &std::path::Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, super::flow::fixture_bytes(name)).unwrap();
    path
}
