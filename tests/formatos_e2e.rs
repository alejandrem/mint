use mint::musica::MusicLibrary;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn isolated_local_app_data() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "mint-formatos-e2e-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&path).expect("temp local app data dir");
    path
}

fn run_mint(local_app_data: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mint"))
        .args(args)
        .env("LOCALAPPDATA", local_app_data)
        .output()
        .expect("Mint binary should start")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn fixture_dir() -> PathBuf {
    let dir = isolated_local_app_data();
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn txt_renombrado_a_mp4_es_rechazado_y_no_se_coloca_como_fondo() {
    let local_app_data = isolated_local_app_data();
    let dir = fixture_dir();
    let fake = dir.join("fake.mp4");
    fs::write(&fake, b"esto es texto, no un video").unwrap();

    let apply = run_mint(&local_app_data, &["wallpaper", fake.to_str().unwrap()]);
    assert!(!apply.status.success(), "el renombrado no debió aplicarse");
    assert!(
        stderr(&apply).contains("renombrado a mp4"),
        "stderr: {}",
        stderr(&apply)
    );

    let status = run_mint(&local_app_data, &["wallpaper-status"]);
    assert!(status.status.success());
    assert!(
        stdout(&status).contains("wallpaper-persistencia: ninguna"),
        "nada debió quedar como fondo: {}",
        stdout(&status)
    );

    let _ = fs::remove_dir_all(local_app_data);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn txt_renombrado_a_mp3_es_rechazado_y_cancion_status_lo_dice() {
    let local_app_data = isolated_local_app_data();
    let dir = fixture_dir();
    let fake = dir.join("fake.mp3");
    fs::write(&fake, b"esto es texto, no una cancion").unwrap();

    let play = run_mint(&local_app_data, &["music", fake.to_str().unwrap()]);
    assert!(!play.status.success(), "el renombrado no debió sonar");
    assert!(
        stderr(&play).contains("renombrado a mp3"),
        "stderr: {}",
        stderr(&play)
    );

    let status = run_mint(&local_app_data, &["cancion-status", fake.to_str().unwrap()]);
    assert!(status.status.success());
    assert!(
        stdout(&status).contains("archivo renombrado a mp3"),
        "stdout: {}",
        stdout(&status)
    );

    let current = run_mint(&local_app_data, &["cancion-status"]);
    assert!(stdout(&current).contains("cancion-actual: ninguna"));

    let tone = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("audio")
        .join("tone.mp3");
    let valid = run_mint(&local_app_data, &["cancion-status", tone.to_str().unwrap()]);
    assert!(valid.status.success());
    assert!(stdout(&valid).contains("tone.mp3"), "{}", stdout(&valid));

    let _ = fs::remove_dir_all(local_app_data);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn carpeta_con_renombrado_lo_salta_y_solo_deja_el_valido() {
    let dir = fixture_dir();
    let tone = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("audio")
        .join("tone.mp3");
    fs::copy(&tone, dir.join("real.mp3")).unwrap();
    fs::write(dir.join("fake.mp3"), b"texto renombrado").unwrap();

    let library = MusicLibrary::scan(&dir).unwrap();

    assert_eq!(library.tracks().len(), 1);
    assert!(library.tracks()[0].0.ends_with("real.mp3"));
    let _ = fs::remove_dir_all(dir);
}

/// El positivo: un MP4 válido sí se coloca como fondo (y restore lo
/// limpia). Cambia el escritorio real, por eso va ignorado; correrlo a
/// mano con el fondo a la vista.
#[cfg(windows)]
#[test]
#[ignore = "requiere un escritorio interactivo de Windows; cambia temporalmente el fondo"]
fn mp4_valido_si_se_coloca_como_fondo() {
    let local_app_data = isolated_local_app_data();
    let video = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("video")
        .join("sample.mp4");

    let apply = run_mint(&local_app_data, &["wallpaper", video.to_str().unwrap()]);
    let during = run_mint(&local_app_data, &["wallpaper-status"]);
    let restore = run_mint(&local_app_data, &["restore-wallpaper"]);
    let after = run_mint(&local_app_data, &["wallpaper-status"]);

    assert!(apply.status.success(), "{}", stderr(&apply));
    assert!(
        stdout(&during).contains("sample.mp4"),
        "{}",
        stdout(&during)
    );
    assert!(restore.status.success(), "{}", stderr(&restore));
    assert!(
        stdout(&after).contains("wallpaper-persistencia: ninguna"),
        "{}",
        stdout(&after)
    );

    let _ = fs::remove_dir_all(local_app_data);
}
