use std::{io, path::Path};
#[path = "desktop_layout.rs"]
mod desktop_layout;
mod display;
mod dpi_awareness;
mod persistence;
pub use dpi_awareness::initialize as initialize_dpi_awareness;
pub(crate) use persistence::{
    autostart_status, clear_video_wallpaper, load_video_wallpaper, save_video_wallpaper,
};

const RUNTIME_ARG: &str = "__mint_wallpaper_runtime";

pub fn start(video: &Path) -> io::Result<()> {
    #[cfg(windows)]
    return native::start(video, RUNTIME_ARG);
    #[cfg(not(windows))]
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "video wallpaper disponible solo en Windows",
    ))
}

pub fn stop_if_running() -> io::Result<()> {
    #[cfg(windows)]
    return native::signal_stop();
    #[cfg(not(windows))]
    Ok(())
}

pub(crate) fn read_last_error() -> Option<String> {
    #[cfg(windows)]
    return native::read_last_error();
    #[cfg(not(windows))]
    None
}

pub(crate) fn clear_last_error() {
    #[cfg(windows)]
    native::clear_last_error();
}

pub(crate) fn read_paused_state() -> Option<(bool, String)> {
    #[cfg(windows)]
    return native::read_paused_state();
    #[cfg(not(windows))]
    None
}

pub fn run(video: String) -> io::Result<()> {
    #[cfg(windows)]
    return native::play(&video);
    #[cfg(not(windows))]
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "video wallpaper disponible solo en Windows",
    ))
}

#[cfg(windows)]
#[path = "runtime_windows.rs"]
mod native;

#[cfg(windows)]
pub(super) struct WallpaperOperationGuard {
    _native: native::WallpaperOperationGuard,
}

#[cfg(not(windows))]
pub(super) struct WallpaperOperationGuard;

pub(super) fn lock_wallpaper_operation() -> io::Result<WallpaperOperationGuard> {
    #[cfg(windows)]
    return Ok(WallpaperOperationGuard {
        _native: native::lock_wallpaper_operation()?,
    });
    #[cfg(not(windows))]
    Ok(WallpaperOperationGuard)
}
