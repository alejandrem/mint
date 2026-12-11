use std::{io, os::windows::ffi::OsStrExt, path::Path};
use windows::{
    Win32::{
        Foundation::HWND,
        Media::MediaFoundation::{
            IMFPMediaPlayer, MF_VERSION, MFP_OPTION_NONE, MFPCreateMediaPlayer, MFSTARTUP_FULL,
            MFShutdown, MFStartup,
        },
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::WindowsAndMessaging::{DestroyWindow, DispatchMessageW, GetMessageW, MSG},
    },
    core::PCWSTR,
};

mod desktop_host;
mod runtime_ipc;
mod wallpaper_callback;
use desktop_host::create_wallpaper_window;
pub(super) struct WallpaperOperationGuard {
    _guard: runtime_ipc::WallpaperOperationGuard,
}

pub(super) fn lock_wallpaper_operation() -> io::Result<WallpaperOperationGuard> {
    Ok(WallpaperOperationGuard {
        _guard: runtime_ipc::WallpaperOperationGuard::acquire()?,
    })
}

pub fn signal_stop() -> io::Result<()> {
    runtime_ipc::signal_stop()
}

pub fn start(video: &Path, runtime_arg: &str) -> io::Result<()> {
    runtime_ipc::start(video, runtime_arg)
}

pub fn play(path: &str) -> io::Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(to_io)?;
    }
    let _com = ComGuard;
    play_inner(Path::new(path))
}

fn play_inner(path: &Path) -> io::Result<()> {
    let stop = runtime_ipc::create_stop_event()?;
    let _stop = HandleGuard(stop);
    unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(to_io)?;
    }
    let _media_foundation = MediaFoundationGuard;
    let window = create_wallpaper_window()?;
    let _window = WindowGuard(window);
    runtime_ipc::close_when_signaled(window);
    let video = wide_os(path);
    let player = create_player(&video, window)?;
    let _player = MediaPlayerGuard(player);
    message_loop()?;
    Ok(())
}

struct ComGuard;

impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

struct MediaFoundationGuard;

impl Drop for MediaFoundationGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
        }
    }
}

struct HandleGuard(windows::Win32::Foundation::HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

struct WindowGuard(HWND);

impl Drop for WindowGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

struct MediaPlayerGuard(IMFPMediaPlayer);

impl Drop for MediaPlayerGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.Stop();
            let _ = self.0.Shutdown();
        }
    }
}

fn create_player(video: &[u16], window: HWND) -> io::Result<IMFPMediaPlayer> {
    let mut player = None;
    let callback = wallpaper_callback::create();
    unsafe {
        MFPCreateMediaPlayer(
            PCWSTR(video.as_ptr()),
            true,
            MFP_OPTION_NONE,
            Some(&callback),
            window,
            Some(&mut player),
        )
        .map_err(to_io)?;
        let player =
            player.ok_or_else(|| io::Error::other("Media Foundation no creó el reproductor"))?;
        let _ = player.SetMute(true);
        Ok(player)
    }
}

fn message_loop() -> io::Result<()> {
    let mut message = MSG::default();
    unsafe {
        loop {
            let result = GetMessageW(&mut message, HWND::default(), 0, 0);
            if result.0 == -1 {
                return Err(io::Error::last_os_error());
            }
            if !result.as_bool() {
                break;
            }
            let _ = DispatchMessageW(&message);
        }
    }
    Ok(())
}

fn wide_os(value: &Path) -> Vec<u16> {
    value.as_os_str().encode_wide().chain(Some(0)).collect()
}
fn to_io(error: windows::core::Error) -> io::Error {
    io::Error::other(error.to_string())
}
