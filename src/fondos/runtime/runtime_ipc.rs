use std::os::windows::process::CommandExt;
use std::{
    io,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};
use windows::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, LPARAM, WAIT_OBJECT_0, WAIT_TIMEOUT,
            WPARAM,
        },
        System::Threading::{
            CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, ReleaseMutex,
            SYNCHRONIZATION_ACCESS_RIGHTS, SetEvent, WaitForSingleObject,
        },
    },
    core::PCWSTR,
};

pub const STOP_EVENT: &str = "Local\\MintWallpaperRuntimeStop";
const READY_EVENT: &str = "Local\\MintWallpaperRuntimeReady";
const WALLPAPER_MUTEX: &str = "Local\\MintWallpaperOperation";
const STATUS_ENV: &str = "MINT_WALLPAPER_STARTUP_STATUS";

pub fn signal_stop() -> io::Result<()> {
    let name = wide(STOP_EVENT);
    unsafe {
        if let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) {
            let result = SetEvent(event);
            let _ = CloseHandle(event);
            result.map_err(to_io)?;
        }
    }
    wait_until_stopped()?;
    remove_staged_runtimes();
    Ok(())
}

pub fn start(video: &Path, runtime_arg: &str) -> io::Result<()> {
    let name = wide(READY_EVENT);
    let ready = unsafe { CreateEventW(None, true, false, PCWSTR(name.as_ptr())).map_err(to_io)? };
    let status_file =
        std::env::temp_dir().join(format!("mint-wallpaper-{}.status", std::process::id()));
    let _ = std::fs::remove_file(&status_file);
    let executable = stage_runtime_executable()?;
    let mut child = match Command::new(&executable)
        .arg(runtime_arg)
        .arg(video)
        .env(STATUS_ENV, &status_file)
        .creation_flags(0x0000_0008)
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            let _ = std::fs::remove_file(executable);
            return Err(error);
        }
    };
    let result = wait_for_ready(&ready, &mut child);
    unsafe {
        let _ = CloseHandle(ready);
    }
    let result = match result {
        Ok(result) => result,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(executable);
            return Err(error);
        }
    };
    if result == WAIT_OBJECT_0 {
        let status = std::fs::read_to_string(&status_file).unwrap_or_default();
        let _ = std::fs::remove_file(status_file);
        if status == "playing" {
            return Ok(());
        }
        let _ = signal_stop();
        let _ = std::fs::remove_file(executable);
        return Err(io::Error::other(if status.is_empty() {
            "Mint no confirmó el inicio del video".to_owned()
        } else {
            status
        }));
    }
    if result == WAIT_TIMEOUT {
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_file(executable);
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "Mint no pudo iniciar el renderizador de video",
        ));
    }
    let _ = std::fs::remove_file(executable);
    Err(io::Error::last_os_error())
}

pub(super) struct WallpaperOperationGuard(windows::Win32::Foundation::HANDLE);

impl WallpaperOperationGuard {
    pub(super) fn acquire() -> io::Result<Self> {
        Self::acquire_named(WALLPAPER_MUTEX)
    }

    fn acquire_named(name: &str) -> io::Result<Self> {
        let name = wide(name);
        let mutex = unsafe { CreateMutexW(None, true, PCWSTR(name.as_ptr())).map_err(to_io)? };
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = CloseHandle(mutex);
            }
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "ya se está realizando otra operación de fondos; inténtalo de nuevo en 10 segundos",
            ));
        }
        Ok(Self(mutex))
    }
}

impl Drop for WallpaperOperationGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

fn stage_runtime_executable() -> io::Result<PathBuf> {
    let path =
        std::env::temp_dir().join(format!("mint-wallpaper-runtime-{}.exe", std::process::id()));
    std::fs::copy(std::env::current_exe()?, &path)?;
    Ok(path)
}

fn remove_staged_runtimes() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.file_name().is_some_and(|name| {
            name.to_string_lossy()
                .starts_with("mint-wallpaper-runtime-")
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        }) {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn wait_for_ready(
    event: &windows::Win32::Foundation::HANDLE,
    child: &mut std::process::Child,
) -> io::Result<windows::Win32::Foundation::WAIT_EVENT> {
    for _ in 0..100 {
        let status = unsafe { WaitForSingleObject(*event, 100) };
        if status == WAIT_OBJECT_0 {
            return Ok(status);
        }
        if let Some(exit) = child.try_wait()? {
            return Err(io::Error::other(format!(
                "el runtime de Mint terminó al iniciar ({exit})"
            )));
        }
    }
    Ok(WAIT_TIMEOUT)
}

pub fn create_stop_event() -> io::Result<windows::Win32::Foundation::HANDLE> {
    let name = wide(STOP_EVENT);
    unsafe { CreateEventW(None, true, false, PCWSTR(name.as_ptr())).map_err(to_io) }
}

pub fn report_startup(status: &str) {
    let name = wide(READY_EVENT);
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

fn wait_until_stopped() -> io::Result<()> {
    let name = wide(STOP_EVENT);
    for _ in 0..100 {
        let event = unsafe {
            OpenEventW(
                SYNCHRONIZATION_ACCESS_RIGHTS(0x0010_0000),
                false,
                PCWSTR(name.as_ptr()),
            )
        };
        match event {
            Ok(handle) => {
                unsafe {
                    let _ = CloseHandle(handle);
                }
                thread::sleep(Duration::from_millis(50));
            }
            Err(_) => return Ok(()),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "el renderizador de Mint no se detuvo a tiempo",
    ))
}

pub fn close_when_signaled(window: windows::Win32::Foundation::HWND) {
    let name = wide(STOP_EVENT);
    thread::spawn(move || unsafe {
        if let Ok(event) = OpenEventW(
            SYNCHRONIZATION_ACCESS_RIGHTS(0x0010_0000),
            false,
            PCWSTR(name.as_ptr()),
        ) {
            if WaitForSingleObject(event, INFINITE) == WAIT_OBJECT_0 {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    window,
                    windows::Win32::UI::WindowsAndMessaging::WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
            let _ = CloseHandle(event);
        }
    });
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
    use std::{
        process::Command,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT_MUTEX: AtomicU64 = AtomicU64::new(0);
    const CHILD_MUTEX_ENV: &str = "MINT_TEST_WALLPAPER_MUTEX_NAME";
    const CHILD_MUTEX_TEST: &str = concat!(
        "fondos::runtime::native::runtime_ipc::tests::",
        "wallpaper_mutex_rejects_a_concurrent_process"
    );

    #[test]
    fn wallpaper_mutex_rejects_a_second_owner_and_can_be_reacquired_after_drop() {
        let name = format!(
            "Local\\MintWallpaperOperationTest-{}-{}",
            std::process::id(),
            NEXT_MUTEX.fetch_add(1, Ordering::Relaxed)
        );
        let first = WallpaperOperationGuard::acquire_named(&name).unwrap();

        let error = match WallpaperOperationGuard::acquire_named(&name) {
            Ok(_) => panic!(
                "a second wallpaper operation must be rejected while the first owns the mutex"
            ),
            Err(error) => error,
        };
        assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
        assert!(error.to_string().contains("10 segundos"));

        drop(first);
        let retry = WallpaperOperationGuard::acquire_named(&name).unwrap();
        drop(retry);
    }

    #[test]
    fn wallpaper_mutex_rejects_a_concurrent_process() {
        if let Some(name) = std::env::var_os(CHILD_MUTEX_ENV) {
            let error =
                match WallpaperOperationGuard::acquire_named(name.to_string_lossy().as_ref()) {
                    Ok(_) => panic!("another process owns the wallpaper mutex"),
                    Err(error) => error,
                };
            assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
            return;
        }

        let name = format!(
            "Local\\MintWallpaperOperationProcessTest-{}-{}",
            std::process::id(),
            NEXT_MUTEX.fetch_add(1, Ordering::Relaxed)
        );
        let owner = WallpaperOperationGuard::acquire_named(&name).unwrap();
        let output = Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg(CHILD_MUTEX_TEST)
            .env(CHILD_MUTEX_ENV, &name)
            .output()
            .unwrap();

        assert!(
            output.status.success(),
            "child test failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        drop(owner);
    }

    #[test]
    fn runtime_is_staged_as_a_separate_executable_copy() {
        let staged = stage_runtime_executable().unwrap();
        let current = std::env::current_exe().unwrap();
        assert_ne!(staged, current);
        assert!(std::fs::metadata(&staged).unwrap().len() > 0);
        std::fs::remove_file(staged).unwrap();
    }
}
