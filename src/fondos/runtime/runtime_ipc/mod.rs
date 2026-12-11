//! IPC entre procesos del wallpaper, dividido en una tarea por archivo:
//! - `start`: lanzar el proceso runtime y esperar su confirmación.
//! - `stop`: señalar la parada, esperar que salga y limpiar staged.
//! - `operation_guard`: mutex global que serializa operaciones de fondo.
//! - `signals`: eventos de stop/ready que usa el proceso runtime.
//! - `record`: registro del lanzamiento activo (para que otro proceso
//!   `mint` pueda señalar y limpiar exactamente ese runtime).
//!
//! Cada lanzamiento tiene identidad única (`new_launch_id`): sus eventos
//! y su archivo de estado no se comparten con corridas anteriores. Todo
//! el estado vive en `%LOCALAPPDATA%\Mint\runtime\`, nada en `%TEMP%`
//! (salvo la limpieza de residuos de versiones anteriores). Cada handle
//! abierto se cierra en el mismo ámbito que lo abrió, salvo el mutex de
//! operación, cuyo dueño es `WallpaperOperationGuard`.

mod operation_guard;
mod record;
mod signals;
mod start;
mod stop;

pub(super) use operation_guard::WallpaperOperationGuard;
pub(super) use signals::{close_when_signaled, create_stop_event, report_startup};
pub(super) use start::start;
pub(super) use stop::signal_stop;

pub(super) const STOP_EVENT: &str = "Local\\MintWallpaperRuntimeStop";
const READY_EVENT: &str = "Local\\MintWallpaperRuntimeReady";
const WALLPAPER_MUTEX: &str = "Local\\MintWallpaperOperation";
pub(super) const STATUS_ENV: &str = "MINT_WALLPAPER_STARTUP_STATUS";
pub(super) const STOP_EVENT_ENV: &str = "MINT_WALLPAPER_STOP_EVENT";
pub(super) const READY_EVENT_ENV: &str = "MINT_WALLPAPER_READY_EVENT";

pub(super) fn runtime_dir() -> std::path::PathBuf {
    crate::miniconsultas::bateria::mint_config_dir().join("runtime")
}

pub(super) fn last_error_path() -> std::path::PathBuf {
    runtime_dir().join("last-error.txt")
}

/// Persiste el último error del runtime para la próxima invocación: el
/// proceso detached no tiene terminal, este archivo es su voz (#23).
pub(super) fn write_last_error(message: &str, video: &std::path::Path) {
    let _ = write_last_error_at(&last_error_path(), message, video);
}

fn write_last_error_at(
    path: &std::path::Path,
    message: &str,
    video: &std::path::Path,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(
        path,
        format!("error={message}\nvideo={}\n", video.display()),
    )
}

pub(super) fn read_last_error() -> Option<String> {
    read_last_error_at(&last_error_path())
}

fn read_last_error_at(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    text.lines()
        .find_map(|line| line.strip_prefix("error="))
        .map(str::trim)
        .filter(|message| !message.is_empty())
        .map(str::to_string)
}

pub(super) fn clear_last_error() {
    let _ = std::fs::remove_file(last_error_path());
}

pub(super) fn paused_state_path() -> std::path::PathBuf {
    runtime_dir().join("paused-state.txt")
}

/// Estado de reproducción publicado por el runtime en cada cambio, para
/// `wallpaper-status` y tests: `paused=true|false reason=<motivo>`.
pub(super) fn write_paused_state(paused: bool, reason: &str) {
    let _ = write_paused_state_at(&paused_state_path(), paused, reason);
}

fn write_paused_state_at(
    path: &std::path::Path,
    paused: bool,
    reason: &str,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, format!("paused={paused}\nreason={reason}\n"))
}

pub(super) fn read_paused_state() -> Option<(bool, String)> {
    read_paused_state_at(&paused_state_path())
}

fn read_paused_state_at(path: &std::path::Path) -> Option<(bool, String)> {
    let text = std::fs::read_to_string(path).ok()?;
    let paused = text.lines().find_map(|line| {
        line.strip_prefix("paused=")
            .map(|value| value.split_whitespace().next() == Some("true"))
    })?;
    let reason = text
        .lines()
        .find_map(|line| line.strip_prefix("reason="))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("sin pausa")
        .to_string();
    Some((paused, reason))
}

pub(super) fn clear_paused_state() {
    let _ = std::fs::remove_file(paused_state_path());
}

/// Identidad única por lanzamiento: proceso + instante + contador del
/// proceso. Suficiente para nombres de eventos y archivos de estado que
/// no colisionan entre corridas (las operaciones además van serializadas
/// por el mutex global).
pub(super) fn new_launch_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    format!(
        "{}-{nanos}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

pub(super) fn stop_event_name(launch_id: &str) -> String {
    format!("Local\\MintWallpaperRuntimeStop-{launch_id}")
}

pub(super) fn ready_event_name(launch_id: &str) -> String {
    format!("Local\\MintWallpaperRuntimeReady-{launch_id}")
}

pub(super) fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

pub(super) fn to_io(error: windows::core::Error) -> std::io::Error {
    std::io::Error::other(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_error_roundtrips_at_an_explicit_path() {
        let dir = std::env::temp_dir().join(format!("mint-lasterror-{}", std::process::id()));
        let path = dir.join("last-error.txt");
        write_last_error_at(
            &path,
            "códec no soportado (0xC00D5212)",
            std::path::Path::new(r"C:\v.mp4"),
        )
        .unwrap();
        assert_eq!(
            read_last_error_at(&path).as_deref(),
            Some("códec no soportado (0xC00D5212)")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn paused_state_roundtrips_at_an_explicit_path() {
        let dir = std::env::temp_dir().join(format!("mint-paused-{}", std::process::id()));
        let path = dir.join("paused-state.txt");
        write_paused_state_at(&path, true, "ventana maximizada").unwrap();
        assert_eq!(
            read_paused_state_at(&path),
            Some((true, "ventana maximizada".to_string()))
        );
        write_paused_state_at(&path, false, "sin pausa").unwrap();
        assert_eq!(
            read_paused_state_at(&path),
            Some((false, "sin pausa".to_string()))
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn launch_ids_are_unique_and_embedded_in_event_names() {
        let first = new_launch_id();
        let second = new_launch_id();
        assert_ne!(first, second);
        assert_ne!(stop_event_name(&first), stop_event_name(&second));
        assert_ne!(ready_event_name(&first), ready_event_name(&second));
        assert!(stop_event_name(&first).contains(&first));
        assert!(ready_event_name(&first).contains(&first));
    }
}
