use crate::fondos::runtime::desktop_layout::{DesktopCandidates, choose_parent};
use std::io;
use windows::{
    Win32::{
        Foundation::{BOOL, HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            EnumChildWindows, EnumWindows, FindWindowExW, FindWindowW, GWL_EXSTYLE, GetClassNameW,
            GetParent, GetWindowLongPtrW, SMTO_NORMAL, SendMessageTimeoutW,
            WS_EX_NOREDIRECTIONBITMAP,
        },
    },
    core::PCWSTR,
};

pub struct DesktopParent {
    pub parent: HWND,
    pub behind: HWND,
}

pub fn find() -> io::Result<DesktopParent> {
    unsafe {
        let progman = FindWindowW(PCWSTR(wide("Progman").as_ptr()), PCWSTR::null());
        if progman.0 == 0 {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Windows no devolvió la ventana Progman del escritorio",
            ));
        }
        wake_desktop(progman);
        let shell = find_shell_child(progman).unwrap_or_default();
        let sibling = find_sibling_worker().map_or(0, |w| w.parent.0);
        let nested = find_nested_worker(progman).map_or(0, |w| w.parent.0);
        let choice = choose_parent(DesktopCandidates {
            raised: is_raised_desktop(progman),
            shell: shell.0,
            shell_parent: if shell.0 == 0 { 0 } else { GetParent(shell).0 },
            sibling_worker: sibling,
            nested_worker: nested,
        })
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "Mint no encontró una capa válida del escritorio de Windows",
            )
        })?;
        Ok(DesktopParent {
            parent: HWND(choice.parent),
            behind: HWND(choice.behind),
        })
    }
}

fn wake_desktop(progman: HWND) {
    let mut result = 0usize;
    unsafe {
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0xD),
            LPARAM(1),
            SMTO_NORMAL,
            1000,
            Some(&mut result),
        );
    }
}

fn is_raised_desktop(progman: HWND) -> bool {
    unsafe { GetWindowLongPtrW(progman, GWL_EXSTYLE) & WS_EX_NOREDIRECTIONBITMAP.0 as isize != 0 }
}

fn find_shell_child(parent: HWND) -> Option<HWND> {
    let mut shell = HWND::default();
    unsafe {
        let _ = EnumChildWindows(
            parent,
            Some(find_shell),
            LPARAM(&mut shell as *mut HWND as isize),
        );
    }
    (shell.0 != 0).then_some(shell)
}

fn find_sibling_worker() -> Option<DesktopParent> {
    let mut worker = HWND::default();
    unsafe {
        let _ = EnumWindows(
            Some(find_sibling),
            LPARAM(&mut worker as *mut HWND as isize),
        );
    }
    (worker.0 != 0).then_some(DesktopParent {
        parent: worker,
        behind: HWND::default(),
    })
}

fn find_nested_worker(progman: HWND) -> Option<DesktopParent> {
    let mut worker = HWND::default();
    unsafe {
        let _ = EnumChildWindows(
            progman,
            Some(find_worker_child),
            LPARAM(&mut worker as *mut HWND as isize),
        );
    }
    (worker.0 != 0).then_some(DesktopParent {
        parent: worker,
        behind: HWND::default(),
    })
}

unsafe extern "system" fn find_shell(window: HWND, data: LPARAM) -> BOOL {
    if class_name(window) == "SHELLDLL_DefView" {
        unsafe {
            *(data.0 as *mut HWND) = window;
        }
        return BOOL(0);
    }
    BOOL(1)
}

unsafe extern "system" fn find_sibling(window: HWND, data: LPARAM) -> BOOL {
    if find_shell_child(window).is_some() {
        let class = wide("WorkerW");
        let worker = unsafe {
            FindWindowExW(
                HWND::default(),
                window,
                PCWSTR(class.as_ptr()),
                PCWSTR::null(),
            )
        };
        if worker.0 != 0 {
            unsafe {
                *(data.0 as *mut HWND) = worker;
            }
            return BOOL(0);
        }
    }
    BOOL(1)
}

unsafe extern "system" fn find_worker_child(window: HWND, data: LPARAM) -> BOOL {
    if class_name(window) == "WorkerW" && find_shell_child(window).is_none() {
        unsafe {
            *(data.0 as *mut HWND) = window;
        }
        return BOOL(0);
    }
    BOOL(1)
}

fn class_name(window: HWND) -> String {
    let mut name = [0u16; 64];
    let length = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..length.max(0) as usize])
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
