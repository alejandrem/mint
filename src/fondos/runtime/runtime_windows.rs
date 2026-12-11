use std::{io, os::windows::ffi::OsStrExt, path::Path};
use windows::{
    Win32::{
        Foundation::HWND,
        Media::MediaFoundation::{
            IMFPMediaPlayer, MF_VERSION, MFP_OPTION_NONE, MFPCreateMediaPlayer, MFSTARTUP_FULL,
            MFShutdown, MFStartup,
        },
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG},
    },
    core::PCWSTR,
};

mod desktop_host;
mod runtime_ipc;
mod wallpaper_callback;
use desktop_host::create_wallpaper_window;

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
    let result = play_inner(Path::new(path));
    unsafe {
        CoUninitialize();
    }
    result
}

fn play_inner(path: &Path) -> io::Result<()> {
    let stop = runtime_ipc::create_stop_event()?;
    unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(to_io)?;
    }
    let window = create_wallpaper_window()?;
    runtime_ipc::close_when_signaled(window);
    let video = wide_os(path);
    let player = create_player(&video, window)?;
    message_loop()?;
    unsafe {
        let _ = player.Stop();
        let _ = player.Shutdown();
        let _ = MFShutdown();
        let _ = windows::Win32::Foundation::CloseHandle(stop);
    }
    Ok(())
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
        while GetMessageW(&mut message, HWND::default(), 0, 0).as_bool() {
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
