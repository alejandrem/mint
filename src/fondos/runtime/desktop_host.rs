//! Crea la ventana hija del escritorio donde Media Foundation dibuja el
//! video: ocupa todo el escritorio virtual y queda detrás de los iconos.
//! La ventana es 100% nuestra: se crea y se destruye acá, nunca se toca
//! la ventana padre.

use std::io;
use windows::{
    Win32::{
        Foundation::{
            COLORREF, ERROR_CLASS_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT,
            WIN32_ERROR, WPARAM,
        },
        Graphics::Gdi::CreateSolidBrush,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, IsWindowVisible,
            PostQuitMessage, RegisterClassW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SW_SHOW,
            SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WM_CLOSE, WM_DESTROY,
            WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_TOOLWINDOW, WS_VISIBLE,
        },
    },
    core::PCWSTR,
};

#[path = "desktop_parent.rs"]
mod desktop_parent;
const CLASS: &str = "MintWallpaperHost";

pub fn create_wallpaper_window() -> io::Result<HWND> {
    let class = wide(CLASS);
    // SAFETY: sin punteros propios; pedir el handle del módulo del proceso.
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }.map_err(to_io)?;
    register_class(&class, instance.into())?;
    // El padre viene de desktop_parent::find() (error antes de crear nada
    // si no hay capa válida) y no es nuestro: solo lo usamos como parent y
    // como ancla de z-order, jamás lo destruimos. El HWND devuelto pasa a
    // ser del caller (`WindowGuard` en runtime_windows), y `class` vive
    // hasta terminar de crear la ventana.
    let target = desktop_parent::find()?;
    // SAFETY: GetSystemMetrics solo lee métricas del sistema, sin punteros.
    let virtual_width = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
    let virtual_height = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };
    let size = crate::fondos::runtime::display::physical_size(virtual_width, virtual_height)
        .ok_or_else(|| io::Error::other("Windows devolvió dimensiones de escritorio inválidas"))?;
    let (width, height) = (size.width, size.height);
    // SAFETY: clase e instancia vivas durante la llamada; parent/behind
    // son HWND de Explorer vigentes según find() en esta misma sesión.
    #[rustfmt::skip]
    let hwnd = unsafe {
        CreateWindowExW(WS_EX_TOOLWINDOW, PCWSTR(class.as_ptr()), PCWSTR(class.as_ptr()),
            WS_CHILD | WS_CLIPSIBLINGS | WS_VISIBLE, 0, 0, width, height,
            target.parent, None, instance, None)
    };
    if hwnd.0 == 0 {
        return Err(io::Error::other(format!(
            "CreateWindowExW no pudo crear la ventana del fondo: {}",
            io::Error::last_os_error()
        )));
    }
    let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
    // SAFETY: `hwnd` recién creada por nosotros y `behind` es el ancla de
    // z-order devuelta por find(); no tomamos ownership de `behind`.
    unsafe { SetWindowPos(hwnd, target.behind, 0, 0, width, height, flags) }.map_err(to_io)?;
    // SAFETY: mostrar nuestra propia ventana recién creada.
    let _ = unsafe { ShowWindow(hwnd, SW_SHOW) };
    // Verificación post-creación: si Windows cambió las capas del
    // escritorio, preferimos fallar en voz alta a una ventana tapada
    // reportando éxito. Quien llama recibe el error y el fondo
    // estático de debajo sigue visible.
    // SAFETY: consulta de solo lectura sobre nuestra ventana.
    let window_visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
    if !window_visible {
        // SAFETY: destruye solo la ventana recién creada por nosotros.
        let _ = unsafe { DestroyWindow(hwnd) };
        return Err(io::Error::other(
            "la ventana del fondo no quedó visible en el escritorio",
        ));
    }
    Ok(hwnd)
}

/// Ventana hija donde el reproductor dibuja el video, dentro de la host.
/// Su tamaño/posición por modo lo fija el caller (ver modo::child_rect);
/// puede desbordar al host (Fill/Center grande) y Windows la recorta al
/// área cliente del padre. La clase ya quedó registrada por la host.
pub fn create_video_child(
    parent: HWND,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> io::Result<HWND> {
    let class = wide(CLASS);
    // SAFETY: sin punteros propios; pedir el handle del módulo del proceso.
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }.map_err(to_io)?;
    // SAFETY: `class` vive durante la llamada; `parent` es la host creada
    // por create_wallpaper_window en este proceso e hilo.
    #[rustfmt::skip]
    let hwnd = unsafe {
        CreateWindowExW(WS_EX_TOOLWINDOW, PCWSTR(class.as_ptr()), PCWSTR(class.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS, x, y, width, height,
            parent, None, instance, None)
    };
    if hwnd.0 == 0 {
        return Err(io::Error::other(format!(
            "CreateWindowExW no pudo crear la ventana hija del video: {}",
            io::Error::last_os_error()
        )));
    }
    Ok(hwnd)
}

fn register_class(class: &[u16], instance: HINSTANCE) -> io::Result<()> {
    // Fondo negro para las franjas fuera del rect del video (Fit/Center).
    // El brush vive lo que vive la clase/proceso, a propósito: no se libera.
    // SAFETY: CreateSolidBrush devuelve un HBRUSH nuevo de este proceso.
    let background = unsafe { CreateSolidBrush(COLORREF(0)) };
    // SAFETY: `class` es un buffer del llamante que vive durante la
    // llamada y termina en nulo; window_proc es un puntero a función.
    let atom = unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: PCWSTR(class.as_ptr()),
            hbrBackground: background,
            ..Default::default()
        })
    };
    if atom != 0 {
        return Ok(());
    }
    // SAFETY: GetLastError lee el error que la llamada anterior dejó en
    // este hilo, sin llamadas intermedias que lo pisen.
    let error = unsafe { GetLastError() };
    if class_already_registered(error) {
        // La clase ya estaba registrada en este proceso: CreateWindowExW
        // reutiliza la clase existente, así que registrar dos veces es OK.
        return Ok(());
    }
    Err(io::Error::last_os_error())
}

fn class_already_registered(error: WIN32_ERROR) -> bool {
    error == ERROR_CLASS_ALREADY_EXISTS
}

/// Procedimiento de ventana: lo invoca Windows en el hilo creador con un
/// HWND válido de esta ventana; no guarda estado entre llamadas.
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CLOSE => {
            // SAFETY: `hwnd` es nuestra ventana recibiendo su WM_CLOSE.
            let _ = unsafe { DestroyWindow(hwnd) };
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: PostQuitMessage solo publica el mensaje de salida en
            // la cola de este hilo; sin punteros ni ownership involucrado.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        // SAFETY: reenvía intactos los parámetros que Windows entregó.
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
fn to_io(error: windows::core::Error) -> io::Error {
    io::Error::other(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_class_already_exists_is_accepted_on_reregistration() {
        assert!(class_already_registered(ERROR_CLASS_ALREADY_EXISTS));
        assert!(!class_already_registered(WIN32_ERROR(0)));
        assert!(!class_already_registered(WIN32_ERROR(5)));
    }
}
