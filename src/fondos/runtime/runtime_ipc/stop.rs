//! Detener el runtime: señalar el evento del lanzamiento activo (según
//! el registro en disco), esperar que el proceso salga y borrar solo los
//! archivos de ese lanzamiento. Sin registro, se limpia cualquier staged
//! huérfano de nuestra propia carpeta (y los de %TEMP% de versiones
//! anteriores); nunca archivos de otras apps.

use std::{io, path::Path, thread, time::Duration};
use windows::{
    Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            EVENT_MODIFY_STATE, OpenEventW, SYNCHRONIZATION_ACCESS_RIGHTS, SetEvent,
        },
    },
    core::PCWSTR,
};

use super::{STOP_EVENT, record, runtime_dir, stop_event_name, to_io, wide};

pub fn signal_stop() -> io::Result<()> {
    if let Some(record) = record::load_record() {
        signal_stop_named(&stop_event_name(&record.launch_id))?;
        let _ = std::fs::remove_file(record.staged_exe);
        let _ = std::fs::remove_file(record.status_file);
        super::clear_paused_state();
        record::clear_record();
        return Ok(());
    }
    // Sin registro: compatibilidad con runtimes de la versión anterior
    // (nombre fijo) y limpieza conservadora de huérfanos propios.
    signal_stop_named(STOP_EVENT)?;
    cleanup_orphans();
    Ok(())
}

/// Señala el evento de un lanzamiento concreto y espera a que su proceso
/// suelte el evento (handle único cerrado = proceso terminado).
pub(super) fn signal_stop_named(event_name: &str) -> io::Result<()> {
    let name = wide(event_name);
    // SAFETY: `name` vive durante la llamada; el handle abierto se cierra
    // siempre antes de salir del bloque, haya o no evento que abrir.
    unsafe {
        if let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) {
            let result = SetEvent(event);
            let _ = CloseHandle(event);
            result.map_err(to_io)?;
        }
    }
    wait_until_stopped(event_name)
}

fn wait_until_stopped(event_name: &str) -> io::Result<()> {
    let name = wide(event_name);
    for _ in 0..100 {
        // SAFETY: `name` vive durante cada apertura; cada handle abierto
        // se cierra en la rama Ok antes de seguir iterando.
        let event = unsafe {
            OpenEventW(
                SYNCHRONIZATION_ACCESS_RIGHTS(0x0010_0000),
                false,
                PCWSTR(name.as_ptr()),
            )
        };
        match event {
            Ok(handle) => {
                // SAFETY: handle recién abierto por nosotros en esta
                // iteración; se cierra una vez y no se usa después.
                unsafe {
                    let _ = CloseHandle(handle);
                }
                thread::sleep(Duration::from_millis(50));
            }
            Err(_) => return Ok(()),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "el renderizador de Mint no se detuvo a tiempo",
    ))
}

/// Borra staged huérfanos propios (prefijos mint-runtime- /
/// mint-wallpaper-runtime-) y, solo en nuestra carpeta runtime/, los
/// archivos de estado `.status`. Un staged en uso está bloqueado por
/// Windows y el borrado simplemente falla en silencio: queda intacto.
/// Archivos de otras apps o con otros nombres nunca se tocan.
pub(super) fn cleanup_orphans() {
    cleanup_orphans_in(&runtime_dir(), true);
    cleanup_orphans_in(&std::env::temp_dir(), false);
}

fn cleanup_orphans_in(dir: &Path, include_status_files: bool) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(file_name) = path.file_name() else {
            continue;
        };
        let name = file_name.to_string_lossy();
        let is_staged = (name.starts_with("mint-runtime-")
            || name.starts_with("mint-wallpaper-runtime-"))
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
        let is_status =
            include_status_files && (name.ends_with(".status") || name == "paused-state.txt");
        if is_staged || is_status {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

    fn fixture_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mint-stop-cleanup-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn cleanup_removes_only_own_staged_and_status_files() {
        let dir = fixture_dir();
        for name in [
            "mint-runtime-old.exe",
            "mint-wallpaper-runtime-old.exe",
            "123-456-0.status",
            "keep.txt",
            "otra-app.exe",
            "mint-otro.exe",
        ] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }

        cleanup_orphans_in(&dir, true);

        assert!(!dir.join("mint-runtime-old.exe").exists());
        assert!(!dir.join("mint-wallpaper-runtime-old.exe").exists());
        assert!(!dir.join("123-456-0.status").exists());
        assert!(dir.join("keep.txt").exists(), "archivo ajeno tocado");
        assert!(dir.join("otra-app.exe").exists(), "archivo ajeno tocado");
        assert!(dir.join("mint-otro.exe").exists(), "archivo ajeno tocado");

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn cleanup_in_temp_never_touches_status_files() {
        let dir = fixture_dir();
        std::fs::write(dir.join("mint-wallpaper-runtime-old.exe"), b"x").unwrap();
        std::fs::write(dir.join("ajeno.status"), b"x").unwrap();

        cleanup_orphans_in(&dir, false);

        assert!(!dir.join("mint-wallpaper-runtime-old.exe").exists());
        assert!(dir.join("ajeno.status").exists(), "status ajeno tocado");

        std::fs::remove_dir_all(dir).unwrap();
    }
}
