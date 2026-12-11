//! Eventos con nombre que usa el proceso runtime ya lanzado: crear el de
//! stop, reportar el arranque (playing/error) y cerrar la ventana cuando
//! llega la señal de stop desde otro proceso.

use std::io;
use windows::{
    Win32::{
        Foundation::{CloseHandle, LPARAM, WAIT_OBJECT_0, WPARAM},
        System::Threading::{
            CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SYNCHRONIZATION_ACCESS_RIGHTS,
            SetEvent, WaitForSingleObject,
        },
    },
    core::PCWSTR,
};

use super::{READY_EVENT, READY_EVENT_ENV, STATUS_ENV, STOP_EVENT, STOP_EVENT_ENV, to_io, wide};

fn env_event_name(variable: &str, fallback: &str) -> String {
    std::env::var(variable)
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

fn stop_event_name() -> String {
    env_event_name(STOP_EVENT_ENV, STOP_EVENT)
}

fn ready_event_name() -> String {
    env_event_name(READY_EVENT_ENV, READY_EVENT)
}

pub fn create_stop_event() -> io::Result<windows::Win32::Foundation::HANDLE> {
    let name = wide(&stop_event_name());
    // SAFETY: `name` vive durante la llamada; el handle devuelto pasa a
    // ser del llamante, que lo guarda en un HandleGuard (runtime_windows).
    unsafe { CreateEventW(None, true, false, PCWSTR(name.as_ptr())).map_err(to_io) }
}

pub fn report_startup(status: &str) {
    let name = wide(&ready_event_name());
    // SAFETY: `name` vive durante la llamada; el handle abierto se cierra
    // siempre dentro del bloque, sin retornos tempranos intermedios.
    unsafe {
        if let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) {
            let already_signaled = WaitForSingleObject(event, 0) == WAIT_OBJECT_0;
            if !already_signaled && let Some(path) = std::env::var_os(STATUS_ENV) {
                let _ = std::fs::write(path, status);
            }
            let _ = SetEvent(event);
            let _ = CloseHandle(event);
        }
    }
}

pub fn close_when_signaled(window: windows::Win32::Foundation::HWND) {
    let name = wide(&stop_event_name());
    // SAFETY: el hilo mueve `name` y copia el HWND (Copy); el handle que
    // abre lo cierra él mismo al salir, y a la ventana solo le manda un
    // PostMessage asíncrono, sin desreferenciarla desde este hilo.
    std::thread::spawn(move || {
        // SAFETY: `name` lo movió el closure y vive en este hilo; el
        // handle abierto se cierra al final de este mismo ámbito.
        let opened = unsafe {
            OpenEventW(
                SYNCHRONIZATION_ACCESS_RIGHTS(0x0010_0000),
                false,
                PCWSTR(name.as_ptr()),
            )
        };
        if let Ok(event) = opened {
            // SAFETY: `event` es el handle recién abierto en este hilo.
            let signaled = unsafe { WaitForSingleObject(event, INFINITE) };
            if signaled == WAIT_OBJECT_0 {
                // SAFETY: PostMessage no desreferencia la ventana; solo
                // publica WM_CLOSE en su cola si aún existe.
                let _ = unsafe {
                    windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        window,
                        windows::Win32::UI::WindowsAndMessaging::WM_CLOSE,
                        WPARAM(0),
                        LPARAM(0),
                    )
                };
            }
            // SAFETY: mismo handle de arriba, se cierra una vez al salir.
            let _ = unsafe { CloseHandle(event) };
        }
    });
}
