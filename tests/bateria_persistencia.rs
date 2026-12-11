use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn isolated_local_app_data() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "mint-e2e-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&path).expect("temp local app data dir");
    path
}

fn run_mint(local_app_data: &std::path::Path, args: &[&str]) -> Output {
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

/// Pasos 1–3 y 5 (modo limpio) del flujo manual verificado por el
/// desarrollador: ver batería, fijar umbral, comprobar que quedó guardado
/// y consultar el estado de persistencia. Corre con `LOCALAPPDATA` aislado
/// para no tocar la configuración real de la máquina.
#[cfg(windows)]
#[test]
fn bateria_umbral_y_status_e2e() {
    let local_app_data = isolated_local_app_data();

    let battery = run_mint(&local_app_data, &["bateria"]);
    assert!(battery.status.success(), "bateria: {}", stderr(&battery));
    let battery_out = stdout(&battery);
    assert!(battery_out.starts_with("Batería:"), "{battery_out}");
    assert!(
        battery_out.contains('%')
            || battery_out.contains("sin batería")
            || battery_out.contains("no disponible"),
        "{battery_out}"
    );

    let set = run_mint(&local_app_data, &["wallpaper-bat-50"]);
    assert!(set.status.success(), "wallpaper-bat-50: {}", stderr(&set));
    assert!(stdout(&set).contains("50%"), "{}", stdout(&set));

    let threshold_file = local_app_data
        .join("Mint")
        .join("wallpaper-bat-threshold.txt");
    let saved = fs::read_to_string(&threshold_file).expect("threshold file");
    assert_eq!(saved.trim(), "50");

    // Reajustar el umbral con el fondo ya corriendo: persiste en el archivo.
    let reset = run_mint(&local_app_data, &["wallpaper-bat-20"]);
    assert!(
        reset.status.success(),
        "wallpaper-bat-20: {}",
        stderr(&reset)
    );
    let saved = fs::read_to_string(&threshold_file).expect("threshold file");
    assert_eq!(saved.trim(), "20");

    let invalid = run_mint(&local_app_data, &["wallpaper-bat-101"]);
    assert!(!invalid.status.success());
    assert!(
        stderr(&invalid).contains("uso: wallpaper-bat-"),
        "{}",
        stderr(&invalid)
    );

    let status = run_mint(&local_app_data, &["wallpaper-status"]);
    assert!(
        status.status.success(),
        "wallpaper-status: {}",
        stderr(&status)
    );
    let status_out = stdout(&status);
    assert!(
        status_out.contains("wallpaper-persistencia: ninguna"),
        "{status_out}"
    );
    assert!(status_out.contains("autostart:"), "{status_out}");

    let _ = fs::remove_dir_all(local_app_data);
}

/// Pasos 4, 5 y 7 del flujo manual: aplicar un video real, verificar
/// persistencia + autostart con `wallpaper-status`, y limpiar con
/// `restore-wallpaper`. Cambia el escritorio de verdad, por eso está
/// ignorado. El paso 6 (reiniciar la PC y comprobar que el fondo vuelve
/// solo) **ya fue verificado manualmente por el desarrollador** y no se
/// automatiza: ningún test reinicia la máquina.
#[cfg(windows)]
#[test]
#[ignore = "requiere un escritorio interactivo de Windows; cambia temporalmente el fondo y el autostart real. El paso de reinicio ya lo verificó el desarrollador a mano."]
fn video_real_persiste_y_se_limpia_e2e() {
    let local_app_data = isolated_local_app_data();
    let video = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("video")
        .join("sample.mp4");

    let apply = run_mint(&local_app_data, &["wallpaper", video.to_str().unwrap()]);
    let during = run_mint(&local_app_data, &["wallpaper-status"]);
    // La limpieza se intenta siempre, aunque algo haya fallado arriba.
    let restore = run_mint(&local_app_data, &["restore-wallpaper"]);
    let after = run_mint(&local_app_data, &["wallpaper-status"]);

    assert!(apply.status.success(), "wallpaper: {}", stderr(&apply));

    let during_out = stdout(&during);
    assert!(during_out.contains("sample.mp4"), "{during_out}");
    assert!(during_out.contains("autostart: registrado"), "{during_out}");

    assert!(restore.status.success(), "restore: {}", stderr(&restore));

    let after_out = stdout(&after);
    assert!(
        after_out.contains("wallpaper-persistencia: ninguna"),
        "{after_out}"
    );
    assert!(
        after_out.contains("autostart: no registrado"),
        "{after_out}"
    );

    let _ = fs::remove_dir_all(local_app_data);
}
