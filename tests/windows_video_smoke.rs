#![cfg(windows)]

use mint::fondos::{apply, restore};
use std::{path::PathBuf, thread, time::Duration};

#[test]
#[ignore = "requires an interactive Windows desktop; temporarily changes the wallpaper"]
fn real_video_wallpaper_starts_and_restores() {
    let video = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("video")
        .join("sample.mp4");

    let start_result = apply(video);
    if start_result.is_ok() {
        thread::sleep(Duration::from_secs(3));
    }
    let restore_result = restore();

    start_result.expect("the real Windows video runtime should start the fixture");
    restore_result.expect("the real Windows video runtime should stop cleanly");
}
