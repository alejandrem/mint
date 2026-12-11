#![cfg(windows)]

//! E2E real del IPC/staging del runtime (#14/#21): identidad única por
//! lanzamiento, staged estable fuera de %TEMP%, supervivencia a un kill
//! forzado (el siguiente arranque no hereda estado residual) y limpieza
//! total al restaurar. Cambia el fondo de verdad, por eso va ignorado.
//! El paso de reinicio de PC ya lo verificó el desarrollador a mano.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn isolated_local_app_data() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "mint-ipc-e2e-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(path.join("Mint")).expect("temp local app data dir");
    path
}

fn run_mint(local_app_data: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mint"))
        .args(args)
        .env("LOCALAPPDATA", local_app_data)
        .output()
        .expect("Mint binary should start")
}

fn parse_record(local_app_data: &Path) -> Option<HashMap<String, String>> {
    let text = fs::read_to_string(
        local_app_data
            .join("Mint")
            .join("runtime")
            .join("current-launch.txt"),
    )
    .ok()?;
    let mut fields = HashMap::new();
    for line in text.lines() {
        if let Some((key, value)) = line.split_once('=') {
            fields.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    Some(fields)
}

fn temp_staged_count() -> usize {
    fs::read_dir(std::env::temp_dir())
        .expect("temp dir")
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (name.starts_with("mint-runtime-") || name.starts_with("mint-wallpaper-runtime-"))
                && name.ends_with(".exe")
        })
        .count()
}

#[test]
#[ignore = "requiere un escritorio interactivo de Windows; cambia el fondo, mata el runtime a la fuerza y limpia el autostart real. El reinicio de PC ya se verificó a mano."]
fn identidad_unica_staged_estable_y_limpieza_tras_kill() {
    let local_app_data = isolated_local_app_data();
    let video = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("video")
        .join("sample.mp4");
    let video_arg = video.to_str().unwrap();

    let apply = run_mint(&local_app_data, &["wallpaper", video_arg]);
    let record1 = parse_record(&local_app_data);
    let runtime_dir = local_app_data.join("Mint").join("runtime");

    let kill = record1
        .as_ref()
        .and_then(|record| record.get("pid"))
        .map(|pid| {
            Command::new("taskkill")
                .args(["/F", "/PID", pid])
                .output()
                .expect("taskkill should start")
        });
    let orphan_left = record1
        .as_ref()
        .and_then(|record| record.get("staged_exe"))
        .is_some_and(|staged| Path::new(staged).is_file());

    let reapply = run_mint(&local_app_data, &["wallpaper", video_arg]);
    let record2 = parse_record(&local_app_data);
    let status = run_mint(&local_app_data, &["wallpaper-status"]);
    let status_out = String::from_utf8_lossy(&status.stdout).into_owned();

    // La limpieza se intenta siempre, aunque algo haya fallado arriba.
    let restore = run_mint(&local_app_data, &["restore-wallpaper"]);
    let leftovers: Vec<String> = fs::read_dir(&runtime_dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let temp_staged = temp_staged_count();

    assert!(
        apply.status.success(),
        "primer wallpaper: {}",
        String::from_utf8_lossy(&apply.stderr)
    );
    let record1 = record1.expect("registro del primer lanzamiento");
    assert!(
        kill.is_some_and(|output| output.status.success()),
        "kill forzado del runtime"
    );
    assert!(
        orphan_left,
        "tras el kill, el staged huérfano debe existir aún"
    );

    assert!(
        reapply.status.success(),
        "segundo wallpaper tras kill: {}",
        String::from_utf8_lossy(&reapply.stderr)
    );
    let record2 = record2.expect("registro del segundo lanzamiento");
    assert_ne!(
        record1.get("launch_id"),
        record2.get("launch_id"),
        "cada lanzamiento debe tener identidad única"
    );
    assert_eq!(
        record1.get("staged_exe"),
        record2.get("staged_exe"),
        "el staged estable por contenido debe ser el mismo archivo"
    );
    assert!(
        status_out.contains("sample.mp4") && status_out.contains("autostart: registrado"),
        "wallpaper-status tras rearranque: {status_out}"
    );

    assert!(
        restore.status.success(),
        "restore: {}",
        String::from_utf8_lossy(&restore.stderr)
    );
    assert!(
        leftovers.is_empty(),
        "sin sobrantes en runtime/: {leftovers:?}"
    );
    assert_eq!(temp_staged, 0, "sin staged de Mint en %TEMP%");

    let _ = fs::remove_dir_all(local_app_data);
}

fn wait_for_status(local_app_data: &Path, needle: &str, timeout: Duration) -> (bool, String) {
    let deadline = Instant::now() + timeout;
    let mut last = String::new();
    while Instant::now() < deadline {
        let output = run_mint(local_app_data, &["wallpaper-status"]);
        last = String::from_utf8_lossy(&output.stdout).into_owned();
        if last.contains(needle) {
            return (true, last);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    (false, last)
}

/// E2E de la pausa por ventana maximizada: con el Bloc de notas al frente
/// y flotante el fondo corre; al maximizarlo se pausa (motivo visible en
/// `wallpaper-status`); al restaurar, se reanuda solo. El runtime publica
/// su estado en `paused-state.txt`, así el test espera por el estado real
/// en vez de dormir tiempos fijos o medir CPU.
#[test]
#[ignore = "requiere escritorio interactivo: abre y maximiza el Bloc de notas y cambia el fondo temporalmente"]
fn maximizada_pausa_y_restaurar_reanuda_e2e() {
    use windows::Win32::{
        Foundation::{BOOL, HWND, LPARAM},
        System::Threading::{AttachThreadInput, GetCurrentThreadId},
        UI::WindowsAndMessaging::{
            BringWindowToTop, EnumWindows, GetClassNameW, GetForegroundWindow,
            GetWindowThreadProcessId, IsZoomed, MSG, PM_NOREMOVE, PeekMessageW, SW_MAXIMIZE,
            SW_RESTORE, SetForegroundWindow, ShowWindow,
        },
    };

    fn bring_to_foreground(hwnd: HWND) {
        // SAFETY: AttachThreadInput es la vía documentada para que un
        // proceso en segundo plano traiga una ventana al frente; el
        // PeekMessage previo crea la cola de mensajes de este hilo, que
        // AttachThreadInput exige.
        unsafe {
            let mut message = MSG::default();
            let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
            let foreground = GetForegroundWindow();
            let foreground_thread = GetWindowThreadProcessId(foreground, None);
            let own_thread = GetCurrentThreadId();
            if foreground_thread != own_thread {
                let _ = AttachThreadInput(own_thread, foreground_thread, true);
                let _ = BringWindowToTop(hwnd);
                let _ = SetForegroundWindow(hwnd);
                let _ = AttachThreadInput(own_thread, foreground_thread, false);
            } else {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }

    fn window_pid(hwnd: HWND) -> u32 {
        // SAFETY: solo lectura del dueño de la ventana.
        unsafe { GetWindowThreadProcessId(hwnd, None) }
    }

    unsafe extern "system" fn collect_windows(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: el llamante pasa un *mut Vec<HWND> local válido durante
        // la enumeración síncrona.
        unsafe {
            (*(data.0 as *mut Vec<HWND>)).push(hwnd);
        }
        BOOL(1)
    }

    fn find_notepad() -> Option<HWND> {
        let mut windows = Vec::new();
        // SAFETY: enumeración síncrona con.collector local, ver collect_windows.
        unsafe {
            let _ = EnumWindows(
                Some(collect_windows),
                LPARAM(&mut windows as *mut Vec<HWND> as isize),
            );
        }
        windows.into_iter().find(|hwnd| {
            let mut buffer = [0u16; 64];
            // SAFETY: buffer local para el nombre de clase.
            let length = unsafe { GetClassNameW(*hwnd, &mut buffer) };
            let class = String::from_utf16_lossy(&buffer[..length.max(0) as usize]);
            class == "Notepad"
        })
    }

    let local_app_data = isolated_local_app_data();
    let video = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("video")
        .join("sample.mp4");

    let mut spawned = Command::new("notepad.exe").spawn().expect("notepad");
    std::thread::sleep(Duration::from_millis(1500));
    let notepad = find_notepad();

    let apply = run_mint(&local_app_data, &["wallpaper", video.to_str().unwrap()]);
    let mut seen_playing = false;
    let mut seen_paused_maximized = false;
    let mut seen_resumed = false;
    if let Some(hwnd) = notepad {
        // SAFETY: operaciones sobre la ventana del Bloc recién abierto.
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        bring_to_foreground(hwnd);
        (seen_playing, _) = wait_for_status(
            &local_app_data,
            "estado: reproduciendo",
            Duration::from_secs(10),
        );

        // SAFETY: idem, maximizar la misma ventana.
        unsafe {
            let _ = ShowWindow(hwnd, SW_MAXIMIZE);
        }
        bring_to_foreground(hwnd);
        let zoomed = unsafe { IsZoomed(hwnd) }.as_bool();
        (seen_paused_maximized, _) = wait_for_status(
            &local_app_data,
            "pausado (ventana maximizada)",
            Duration::from_secs(10),
        );
        let _ = zoomed;

        // SAFETY: idem, restaurar a flotante.
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        bring_to_foreground(hwnd);
        (seen_resumed, _) = wait_for_status(
            &local_app_data,
            "estado: reproduciendo",
            Duration::from_secs(10),
        );

        let pid = window_pid(hwnd);
        if pid != 0 {
            let _ = Command::new("taskkill")
                .args(["/F", "/PID", &pid.to_string()])
                .output();
        }
    }
    let _ = spawned.kill();
    let _ = spawned.wait();

    // La limpieza se intenta siempre.
    let restore = run_mint(&local_app_data, &["restore-wallpaper"]);

    assert!(
        apply.status.success(),
        "wallpaper: {}",
        String::from_utf8_lossy(&apply.stderr)
    );
    assert!(
        notepad.is_some(),
        "no se encontró la ventana del Bloc de notas"
    );
    assert!(
        seen_playing,
        "con ventana flotante al frente debió reproducir"
    );
    assert!(seen_paused_maximized, "maximizada debió pausar el fondo");
    assert!(
        seen_resumed,
        "al restaurar la ventana debió reanudarse solo"
    );
    assert!(
        restore.status.success(),
        "restore: {}",
        String::from_utf8_lossy(&restore.stderr)
    );

    let _ = fs::remove_dir_all(local_app_data);
}
