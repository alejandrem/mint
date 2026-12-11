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
