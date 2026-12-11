use std::process::Command;

fn run_mint(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_mint"))
        .args(args)
        .output()
        .expect("Mint binary should start")
}

#[test]
fn music_rejects_extra_arguments_before_starting_the_player() {
    let output = run_mint(&["music", "library", "unexpected"]);

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("argumentos sobrantes"), "{stderr}");
}

#[test]
fn restore_wallpaper_rejects_extra_arguments_before_touching_the_desktop() {
    let output = run_mint(&["restore-wallpaper", "unexpected"]);

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("argumentos sobrantes"), "{stderr}");
}
