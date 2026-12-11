use std::{io, os::windows::ffi::OsStrExt, path::Path};
use windows::{
    Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        },
        Media::MediaFoundation::{
            IMFPMediaPlayer, MF_VERSION, MFP_OPTION_NONE, MFPCreateMediaPlayer, MFSTARTUP_FULL,
            MFShutdown, MFStartup,
        },
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::WindowsAndMessaging::{
            DestroyWindow, DispatchMessageW, GetClassNameW, GetForegroundWindow, GetMessageW,
            GetWindowRect, KillTimer, MSG, SetTimer, WM_TIMER,
        },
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
    let _player = MediaPlayerGuard(player.clone());
    message_loop(window, &player)?;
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

const PAUSE_TIMER_ID: usize = 1;
const PAUSE_CHECK_INTERVAL_MS: u32 = 1000;

fn message_loop(window: HWND, player: &IMFPMediaPlayer) -> io::Result<()> {
    unsafe {
        SetTimer(window, PAUSE_TIMER_ID, PAUSE_CHECK_INTERVAL_MS, None);
    }
    let mut paused = false;
    let result = run_message_loop(window, player, &mut paused);
    unsafe {
        let _ = KillTimer(window, PAUSE_TIMER_ID);
    }
    result
}

fn run_message_loop(window: HWND, player: &IMFPMediaPlayer, paused: &mut bool) -> io::Result<()> {
    let mut message = MSG::default();
    loop {
        let result = unsafe { GetMessageW(&mut message, HWND::default(), 0, 0) };
        if result.0 == -1 {
            return Err(io::Error::last_os_error());
        }
        if !result.as_bool() {
            break;
        }
        if message.message == WM_TIMER {
            update_pause_state(player, paused, window);
            continue;
        }
        let _ = unsafe { DispatchMessageW(&message) };
    }
    Ok(())
}

/// Pausa el video si hay una app a pantalla completa al frente o si la
/// batería (sin CA) llegó al umbral configurado; reanuda al salir de ahí.
/// Corre en el hilo del message loop, el mismo que creó al reproductor.
fn update_pause_state(player: &IMFPMediaPlayer, paused: &mut bool, own_window: HWND) {
    let battery = crate::miniconsultas::bateria::read().ok();
    let threshold = crate::miniconsultas::bateria::load_threshold();
    let should_pause = should_pause_video(
        foreground_is_fullscreen(own_window),
        battery.as_ref(),
        threshold,
    );
    if should_pause && !*paused {
        let _ = unsafe { player.Pause() };
        *paused = true;
    } else if !should_pause && *paused {
        let _ = unsafe { player.Play() };
        *paused = false;
    }
}

/// Clases del propio escritorio de Explorer: `Progman` ocupa todo el
/// monitor y se vuelve la ventana al frente al hacer clic en el fondo o al
/// cambiar de escritorio virtual, pero no es una app a pantalla completa.
const DESKTOP_CLASS_NAMES: [&str; 6] = [
    "Progman",
    "WorkerW",
    "SHELLDLL_DefView",
    "SysListView32",
    "Shell_TrayWnd",
    "MintWallpaperHost",
];

fn should_pause_video(
    foreground_fullscreen: bool,
    battery: Option<&crate::miniconsultas::bateria::BatteryStatus>,
    threshold_percent: u8,
) -> bool {
    foreground_fullscreen || crate::miniconsultas::bateria::should_pause(battery, threshold_percent)
}

fn is_desktop_class(class_name: &str) -> bool {
    DESKTOP_CLASS_NAMES.contains(&class_name)
}

fn foreground_is_fullscreen(own_window: HWND) -> bool {
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.0 == 0 || foreground == own_window {
            return false;
        }
        if is_desktop_class(&class_name(foreground)) {
            return false;
        }
        let mut rect = RECT::default();
        if GetWindowRect(foreground, &mut rect).is_err() {
            return false;
        }
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return false;
        }
        rect.left <= info.rcMonitor.left
            && rect.top <= info.rcMonitor.top
            && rect.right >= info.rcMonitor.right
            && rect.bottom >= info.rcMonitor.bottom
    }
}

fn class_name(window: HWND) -> String {
    let mut name = [0u16; 128];
    let length = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..length.max(0) as usize])
}

fn wide_os(value: &Path) -> Vec<u16> {
    value.as_os_str().encode_wide().chain(Some(0)).collect()
}
fn to_io(error: windows::core::Error) -> io::Error {
    io::Error::other(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::miniconsultas::bateria::BatteryStatus;

    fn battery(ac_line: Option<bool>, percent: Option<u8>) -> BatteryStatus {
        BatteryStatus {
            ac_line,
            percent,
            charging: false,
            no_battery: false,
        }
    }

    #[test]
    fn desktop_classes_are_not_fullscreen_apps() {
        for class in DESKTOP_CLASS_NAMES {
            assert!(is_desktop_class(class), "{class} debe excluirse");
        }
        assert!(!is_desktop_class("Progman "));
        assert!(!is_desktop_class("Chrome_WidgetWin_1"));
        assert!(!is_desktop_class("ValveSteampowered"));
    }

    #[test]
    fn pause_decision_combines_fullscreen_and_battery() {
        let low = battery(Some(false), Some(49));
        assert!(should_pause_video(false, Some(&low), 50));
        assert!(should_pause_video(true, None, 0));
        assert!(!should_pause_video(false, Some(&low), 20));
        assert!(!should_pause_video(false, None, 50));
        let on_ac = battery(Some(true), Some(10));
        assert!(!should_pause_video(false, Some(&on_ac), 50));
    }
}
