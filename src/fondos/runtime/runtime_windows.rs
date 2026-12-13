//! Runtime nativo del video wallpaper: COM + Media Foundation en el hilo
//! principal, message loop con timer de pausa, y guardas RAII. Todo el
//! `unsafe` de este archivo asume: handles creados acá, liberados acá, y
//! llamadas al player solo desde el hilo que lo creó.

use std::{
    io,
    os::windows::ffi::OsStrExt,
    path::Path,
    sync::{Arc, Mutex},
};
use windows::{
    Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        },
        Media::MediaFoundation::{
            IMFPMediaPlayer, MEDIATYPE_Video, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_VERSION,
            MFCreateSourceReaderFromURL, MFP_OPTION_NONE, MFPCreateMediaPlayer, MFSTARTUP_FULL,
            MFShutdown, MFStartup,
        },
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::WindowsAndMessaging::{
            DestroyWindow, DispatchMessageW, GetClassNameW, GetClientRect, GetForegroundWindow,
            GetMessageW, GetWindowRect, IsZoomed, KillTimer, MSG, SetTimer, WM_TIMER,
        },
    },
    core::PCWSTR,
};

mod desktop_host;
mod runtime_ipc;
mod wallpaper_callback;
use desktop_host::create_wallpaper_window;
pub(super) fn read_last_error() -> Option<String> {
    runtime_ipc::read_last_error()
}

pub(super) fn read_paused_state() -> Option<(bool, String)> {
    runtime_ipc::read_paused_state()
}

pub(super) fn clear_last_error() {
    runtime_ipc::clear_last_error()
}

fn write_last_error(message: &str, video: &Path) {
    runtime_ipc::write_last_error(message, video)
}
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
    // SAFETY: inicializa COM en este hilo (apartamento de un solo hilo, el
    // que luego crea ventana y player); el par `CoUninitialize` es ComGuard.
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
    // SAFETY: MFStartup va antes de crear player/ventana y su par es
    // MediaFoundationGuard, creado apenas esta llamada tiene éxito.
    unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(to_io)?;
    }
    let _media_foundation = MediaFoundationGuard;
    let window = create_wallpaper_window()?;
    let _window = WindowGuard(window);
    runtime_ipc::close_when_signaled(window);
    let video = wide_os(path);
    let failure = Arc::new(Mutex::new(wallpaper_callback::CallbackState::default()));
    let mode = crate::fondos::load_mode();
    let video_window = video_child_for_mode(path, window, mode)?;
    let _video_window = WindowGuard(video_window);
    let player = create_player(&video, video_window, Arc::clone(&failure))?;
    let _player = MediaPlayerGuard(player.clone());
    message_loop(window, &player, &failure, path)?;
    Ok(())
}

struct ComGuard;

impl Drop for ComGuard {
    fn drop(&mut self) {
        // SAFETY: solo existe si CoInitializeEx tuvo éxito en `play`, y
        // este drop corre al final de ese mismo hilo, balanceando la init.
        unsafe { CoUninitialize() };
    }
}

struct MediaFoundationGuard;

impl Drop for MediaFoundationGuard {
    fn drop(&mut self) {
        // SAFETY: la guarda solo se crea tras MFStartup exitoso y el orden
        // de declaración la destruye después de player y ventana.
        unsafe {
            let _ = MFShutdown();
        }
    }
}

struct HandleGuard(windows::Win32::Foundation::HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        // SAFETY: el guard es dueño único del handle del evento de stop
        // desde create_stop_event hasta este drop, una sola vez.
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

struct WindowGuard(HWND);

impl Drop for WindowGuard {
    fn drop(&mut self) {
        // SAFETY: la ventana la creó create_wallpaper_window en este hilo
        // y este guard es su único dueño; se destruye al salir play_inner
        // (y el WM_DESTROY resultante publica el quit del message loop).
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

struct MediaPlayerGuard(IMFPMediaPlayer);

impl Drop for MediaPlayerGuard {
    fn drop(&mut self) {
        // SAFETY: el player es nuestro, vive en este hilo, y el guard es
        // quien lo detiene y apaga antes de soltar la referencia COM.
        unsafe {
            let _ = self.0.Stop();
            let _ = self.0.Shutdown();
        }
    }
}

/// Crea la ventana hija del video con el rect que dicta el modo vigente.
/// Si no se pueden conocer las dimensiones, la hija cubre todo el host
/// (comportamiento histórico del renderer interno).
fn video_child_for_mode(path: &Path, host: HWND, mode: crate::fondos::FitMode) -> io::Result<HWND> {
    let mut client = RECT::default();
    // SAFETY: `client` es una local válida para recibir el rect del host.
    let _ = unsafe { GetClientRect(host, &mut client) };
    let screen_w = (client.right - client.left).max(0) as u32;
    let screen_h = (client.bottom - client.top).max(0) as u32;
    let rect = match probe_video_dims(path) {
        Some((video_w, video_h)) if video_w > 0 && video_h > 0 && screen_w > 0 && screen_h > 0 => {
            crate::fondos::modo::child_rect(mode, video_w, video_h, screen_w, screen_h)
        }
        _ => crate::fondos::modo::Rect {
            left: 0,
            top: 0,
            right: screen_w as i32,
            bottom: screen_h as i32,
        },
    };
    desktop_host::create_video_child(
        host,
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
    )
}

/// Sonda de dimensiones del primer stream de video con SourceReader.
/// Solo lee el tipo nativo; no decodifica nada.
fn probe_video_dims(path: &Path) -> Option<(u32, u32)> {
    let wide = wide_os(path);
    // SAFETY: `wide` vive durante la llamada que crea el reader.
    let reader = unsafe {
        MFCreateSourceReaderFromURL(
            PCWSTR(wide.as_ptr()),
            None::<&windows::Win32::Media::MediaFoundation::IMFAttributes>,
        )
    }
    .ok()?;
    for index in 0..16u32 {
        // SAFETY: el reader es nuestro y sigue vivo durante la sonda.
        let Ok(media_type) = (unsafe { reader.GetNativeMediaType(index, 0) }) else {
            break;
        };
        // SAFETY: media_type es una interfaz MF recién recibida; solo se lee.
        let major = unsafe { media_type.GetMajorType() }.ok()?;
        if major != MEDIATYPE_Video {
            continue;
        }
        // SAFETY: lectura de atributo sobre el media type recién recibido.
        if let Ok(packed) = unsafe { media_type.GetUINT64(&MF_MT_FRAME_SIZE) } {
            return Some(((packed >> 32) as u32, (packed & 0xffff_ffff) as u32));
        }
        let _ = MF_MT_MAJOR_TYPE;
        return None;
    }
    None
}

fn create_player(
    video: &[u16],
    window: HWND,
    failure: wallpaper_callback::SharedCallbackState,
) -> io::Result<IMFPMediaPlayer> {
    let mut player = None;
    let callback = wallpaper_callback::create_with_state(failure);
    // SAFETY: `video` es un buffer terminado en nulo que vive hasta que
    // vuelve la llamada (MF copia la ruta); `callback` es una interfaz
    // COM viva durante la creación y MF toma su propia referencia; la
    // ventana es la creada por create_wallpaper_window en este hilo.
    let created = unsafe {
        MFPCreateMediaPlayer(
            PCWSTR(video.as_ptr()),
            true,
            MFP_OPTION_NONE,
            Some(&callback),
            window,
            Some(&mut player),
        )
    };
    created
        .map_err(|error| io::Error::other(wallpaper_callback::mensaje_error_mf(error.code())))?;
    let player =
        player.ok_or_else(|| io::Error::other("Media Foundation no creó el reproductor"))?;
    // SAFETY: el player recién creado en este hilo/apartamento es nuestro.
    let _ = unsafe { player.SetMute(true) };
    Ok(player)
}

const PAUSE_TIMER_ID: usize = 1;
const PAUSE_CHECK_INTERVAL_MS: u32 = 200;

fn message_loop(
    window: HWND,
    player: &IMFPMediaPlayer,
    failure: &wallpaper_callback::SharedCallbackState,
    video: &Path,
) -> io::Result<()> {
    // SAFETY: timer sobre nuestra ventana, creado y parado en este mismo
    // hilo; el id es único dentro de la ventana (PAUSE_TIMER_ID).
    unsafe {
        SetTimer(window, PAUSE_TIMER_ID, PAUSE_CHECK_INTERVAL_MS, None);
    }
    let result = run_message_loop(window, player, failure);
    // SAFETY: mismo hilo/ventana que SetTimer; se mata antes de que la
    // ventana pueda ser destruida por WindowGuard al salir de play_inner.
    unsafe {
        let _ = KillTimer(window, PAUSE_TIMER_ID);
    }
    match result? {
        Some(message) => {
            // Salida limpia por error post-arranque (#23): persistir el
            // motivo y propagarlo; las guardas destruyen player/ventana y
            // el proceso termina dejando ver el fondo estático de debajo.
            write_last_error(&message, video);
            Err(io::Error::other(message))
        }
        None => Ok(()),
    }
}

fn take_failure(failure: &wallpaper_callback::SharedCallbackState) -> Option<String> {
    failure
        .lock()
        .ok()
        .and_then(|mut state| state.failure.take())
}

fn run_message_loop(
    window: HWND,
    player: &IMFPMediaPlayer,
    failure: &wallpaper_callback::SharedCallbackState,
) -> io::Result<Option<String>> {
    let mut message = MSG::default();
    let mut last_paused_status: Option<(bool, &'static str)> = None;
    loop {
        // SAFETY: `message` es una MSG local válida para recibir; el loop
        // termina con WM_QUIT (0) o error (-1), nunca con punteros crudos.
        let result = unsafe { GetMessageW(&mut message, HWND::default(), 0, 0) };
        if result.0 == -1 {
            return Err(io::Error::last_os_error());
        }
        if !result.as_bool() {
            break;
        }
        if message.message == WM_TIMER {
            if let Some(message) = take_failure(failure) {
                return Ok(Some(message));
            }
            let status = update_pause_state(player, failure, window);
            if last_paused_status != Some(status) {
                runtime_ipc::write_paused_state(status.0, status.1);
                last_paused_status = Some(status);
            }
            continue;
        }
        // SAFETY: el mensaje salió de GetMessageW en este hilo; despacharlo
        // invoca window_proc de nuestra ventana con parámetros de Windows.
        let _ = unsafe { DispatchMessageW(&message) };
    }
    Ok(None)
}

/// Pausa el video si hay una app a pantalla completa al frente o si la
/// batería (sin CA) llegó al umbral configurado; reanuda al salir de ahí.
/// Corre en el hilo del message loop, el mismo que creó al reproductor.
fn update_pause_state(
    player: &IMFPMediaPlayer,
    state: &wallpaper_callback::SharedCallbackState,
    own_window: HWND,
) -> (bool, &'static str) {
    let battery = crate::miniconsultas::bateria::read().ok();
    let threshold = crate::miniconsultas::bateria::load_threshold();
    let cover_reason = foreground_cover_reason(own_window);
    let should_pause = should_pause_video(cover_reason.is_some(), battery.as_ref(), threshold);
    let reason = match cover_reason {
        Some(reason) => reason,
        None if should_pause => "batería baja",
        None => "sin pausa",
    };
    // Publicar la pausa deseada para el callback de fin de pista y tomar
    // el fin pendiente que haya dejado si cortó en pausa.
    let ended = state
        .lock()
        .map(|mut shared| {
            shared.desired_paused = should_pause;
            std::mem::take(&mut shared.ended)
        })
        .unwrap_or(false);
    // SAFETY: `player` se creó en este hilo/apartamento y toda decisión de
    // reproducción se reconcilia acá, cada tick, sin depender de que una
    // sola llamada anterior haya tenido éxito (cruces con el loop del
    // video o cambios de escritorio no pueden dejarlo trabado en pausa).
    if ended {
        // SAFETY: ver arriba (player creado en este hilo).
        let _ = unsafe { player.Stop() };
        if !should_pause {
            let _ = unsafe { player.Play() };
        }
    } else if should_pause {
        // SAFETY: ver arriba.
        let _ = unsafe { player.Pause() };
        // SAFETY: ver arriba.
    } else if unsafe { player.Play() }.is_err() {
        // Play desde estado detenido/terminado puede fallar: reiniciar es
        // la recuperación, nunca dejarlo trabado.
        let _ = unsafe { player.Stop() };
        let _ = unsafe { player.Play() };
    }
    (should_pause, reason)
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

/// Una ventana "cubre" cuando su rect contiene por completo el área
/// indicada (de trabajo o monitor): maximizada llena el área de trabajo,
/// pantalla completa también el monitor entero sobre la barra de tareas.
fn covers_area(rect: &RECT, area: &RECT) -> bool {
    rect.left <= area.left
        && rect.top <= area.top
        && rect.right >= area.right
        && rect.bottom >= area.bottom
}

fn foreground_cover_reason(own_window: HWND) -> Option<&'static str> {
    // SAFETY: sin punteros propios; GetForegroundWindow devuelve un HWND
    // de solo lectura para esta llamada, o null si no hay ventana al frente.
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.0 == 0 || foreground == own_window {
        return None;
    }
    // Las clases del escritorio quedan excluidas antes de comparar
    // rectángulos (ver is_desktop_class): Progman cubre el monitor pero
    // no es una app a pantalla completa.
    if is_desktop_class(&class_name(foreground)) {
        return None;
    }
    // SAFETY: IsZoomed solo lee el estado de la ventana; una app maximizada
    // cuenta como pantalla que cubre, igual que una en fullscreen real.
    let zoomed = unsafe { IsZoomed(foreground) }.as_bool();
    if zoomed {
        return Some("ventana maximizada");
    }
    let mut rect = RECT::default();
    // SAFETY: `rect` es una local válida para recibir el rectángulo; el
    // HWND es de solo lectura.
    let rect_ok = unsafe { GetWindowRect(foreground, &mut rect) };
    if rect_ok.is_err() {
        return None;
    }
    // SAFETY: idem, MonitorFromWindow solo mapea el HWND a su monitor.
    let monitor = unsafe { MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` es una local con cbSize fijado antes de la llamada.
    let info_ok = unsafe { GetMonitorInfoW(monitor, &mut info) };
    if !info_ok.as_bool() {
        return None;
    }
    covers_area(&rect, &info.rcWork).then_some("pantalla completa")
}

fn class_name(window: HWND) -> String {
    let mut name = [0u16; 128];
    // SAFETY: buffer local de 128 u16; la API copia como máximo ese buffer
    // y el largo devuelto se acota con max(0) al cortar.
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
    fn maximized_window_rect_covers_the_work_area() {
        // Rect típico de una ventana maximizada (bordes de 7px): también
        // cubre el área de trabajo aunque no llegue al borde inferior
        // del monitor por la barra de tareas.
        let work = RECT {
            left: 0,
            top: 0,
            right: 1536,
            bottom: 816,
        };
        let maximized = RECT {
            left: -7,
            top: -7,
            right: 1543,
            bottom: 823,
        };
        let floating = RECT {
            left: 100,
            top: 100,
            right: 900,
            bottom: 600,
        };
        assert!(covers_area(&maximized, &work));
        assert!(!covers_area(&floating, &work));
    }

    #[test]
    fn take_failure_returns_the_recorded_error_once() {
        let failure = Arc::new(Mutex::new(wallpaper_callback::CallbackState {
            failure: Some("códec no soportado (0xC00D5212)".to_string()),
            ..Default::default()
        }));
        assert_eq!(
            take_failure(&failure).as_deref(),
            Some("códec no soportado (0xC00D5212)")
        );
        assert_eq!(take_failure(&failure), None);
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
