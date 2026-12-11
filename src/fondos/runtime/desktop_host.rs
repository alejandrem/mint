use std::io;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, PostQuitMessage,
            RegisterClassW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SW_SHOW, SWP_NOACTIVATE,
            SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WM_CLOSE, WM_DESTROY, WNDCLASSW, WS_CHILD,
            WS_CLIPSIBLINGS, WS_EX_TOOLWINDOW, WS_VISIBLE,
        },
    },
    core::PCWSTR,
};

#[path = "desktop_parent.rs"]
mod desktop_parent;
const CLASS: &str = "MintWallpaperHost";

pub fn create_wallpaper_window() -> io::Result<HWND> {
    unsafe {
        let class = wide(CLASS);
        let instance = GetModuleHandleW(PCWSTR::null()).map_err(to_io)?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        });
        let target = desktop_parent::find()?;
        let size = crate::fondos::runtime::display::physical_size(
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
        .ok_or_else(|| io::Error::other("Windows devolvió dimensiones de escritorio inválidas"))?;
        let (width, height) = (size.width, size.height);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            PCWSTR(class.as_ptr()),
            PCWSTR(class.as_ptr()),
            WS_CHILD | WS_CLIPSIBLINGS | WS_VISIBLE,
            0,
            0,
            width,
            height,
            target.parent,
            None,
            instance,
            None,
        );
        if hwnd.0 == 0 {
            return Err(io::Error::other(format!(
                "CreateWindowExW no pudo crear la ventana del fondo: {}",
                io::Error::last_os_error()
            )));
        }
        let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
        SetWindowPos(hwnd, target.behind, 0, 0, width, height, flags).map_err(to_io)?;
        let _ = ShowWindow(hwnd, SW_SHOW);
        Ok(hwnd)
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CLOSE => {
            let _ = unsafe { DestroyWindow(hwnd) };
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
fn to_io(error: windows::core::Error) -> io::Error {
    io::Error::other(error.to_string())
}
