//! IPC entre procesos del wallpaper, dividido en una tarea por archivo:
//! - `start`: lanzar el proceso runtime y esperar su confirmación.
//! - `stop`: señalar la parada, esperar que salga y limpiar staged.
//! - `operation_guard`: mutex global que serializa operaciones de fondo.
//! - `signals`: eventos de stop/ready que usa el proceso runtime.
//!
//! Cada handle abierto se cierra en el mismo ámbito que lo abrió, salvo
//! el mutex de operación, cuyo dueño es `WallpaperOperationGuard`.

mod operation_guard;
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
const STATUS_ENV: &str = "MINT_WALLPAPER_STARTUP_STATUS";

pub(super) fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

pub(super) fn to_io(error: windows::core::Error) -> std::io::Error {
    std::io::Error::other(error.to_string())
}
