use super::flow::{FakeDesktop, Operation};
use mint::fondos::apply_with;
use std::{fs, io};

#[test]
fn replacing_live_video_with_static_image_restores_before_applying_image() {
    let dir = FakeDesktop::fixture_dir();
    let video = dir.join("live.mp4");
    let image = dir.join("still.png");
    fs::write(&video, b"\x00\x00\x00\x18ftypisom").unwrap();
    fs::write(&image, [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).unwrap();
    let mut desktop = FakeDesktop::default();
    apply_with(&video, &mut desktop).unwrap();
    apply_with(&image, &mut desktop).unwrap();
    assert_eq!(
        desktop.operations,
        vec![
            Operation::Restore,
            Operation::Video(video),
            Operation::Restore,
            Operation::Image(image),
        ]
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_live_restore_prevents_image_from_being_applied_under_video() {
    let dir = FakeDesktop::fixture_dir();
    let image = dir.join("still.png");
    fs::write(&image, [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).unwrap();
    let mut desktop = FakeDesktop {
        fail_restore: true,
        ..Default::default()
    };
    assert_eq!(
        apply_with(&image, &mut desktop).unwrap_err().kind(),
        io::ErrorKind::Other
    );
    assert_eq!(desktop.operations, vec![Operation::Restore]);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_live_restore_prevents_replacing_video() {
    let dir = FakeDesktop::fixture_dir();
    let video = dir.join("next.mp4");
    fs::write(&video, b"\x00\x00\x00\x18ftypisom").unwrap();
    let mut desktop = FakeDesktop {
        fail_restore: true,
        ..Default::default()
    };
    assert_eq!(
        apply_with(&video, &mut desktop).unwrap_err().kind(),
        io::ErrorKind::Other
    );
    assert_eq!(desktop.operations, vec![Operation::Restore]);
    assert!(!desktop.live_video);
    fs::remove_dir_all(dir).unwrap();
}
