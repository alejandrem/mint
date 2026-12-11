#![cfg(windows)]

use std::{path::PathBuf, process::Command, thread, time::Duration};

#[test]
#[ignore = "requires an interactive Windows desktop; temporarily changes the wallpaper"]
fn real_video_wallpaper_starts_and_restores() {
    let video = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("video")
        .join("sample.mp4");

    let executable = env!("CARGO_BIN_EXE_mint");
    let start_result = Command::new(executable)
        .arg("wallpaper")
        .arg(video)
        .status();
    if start_result.as_ref().is_ok_and(|status| status.success()) {
        thread::sleep(Duration::from_secs(3));
    }
    let restore_result = Command::new(executable).arg("restore-wallpaper").status();

    assert!(
        start_result.is_ok_and(|status| status.success()),
        "the real Mint executable should start the Windows video runtime"
    );
    assert!(
        restore_result.is_ok_and(|status| status.success()),
        "the real Mint executable should stop the Windows video runtime"
    );
}
