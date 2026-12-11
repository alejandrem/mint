//! Mutex global de operación de wallpaper: una sola operación de fondo
//! (apply/restore) a la vez entre procesos. La segunda se rechaza sin
//! tocar el runtime, con el aviso de reintentar en 10 segundos.

use std::io;
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::{CreateMutexW, ReleaseMutex},
    },
    core::PCWSTR,
};

use super::{WALLPAPER_MUTEX, to_io, wide};

pub(crate) struct WallpaperOperationGuard(windows::Win32::Foundation::HANDLE);

impl WallpaperOperationGuard {
    pub(crate) fn acquire() -> io::Result<Self> {
        Self::acquire_named(WALLPAPER_MUTEX)
    }

    fn acquire_named(name: &str) -> io::Result<Self> {
        let name = wide(name);
        // SAFETY: `name` vive durante la llamada; el handle devuelto es
        // nuestro: o se guarda en el guard (dueño único) o se cierra abajo
        // cuando el mutex ya existía.
        let mutex = unsafe { CreateMutexW(None, true, PCWSTR(name.as_ptr())).map_err(to_io)? };
        // SAFETY: GetLastError lee el error del hilo puesto por la llamada
        // inmediatamente anterior, sin llamadas intermedias que lo pisen.
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            // SAFETY: es el handle recién creado por nosotros; cerrarlo no
            // libera el mutex ajeno, solo nuestra referencia duplicada.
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
        // SAFETY: el guard es el único dueño del handle desde acquire_named
        // hasta este drop; liberar y cerrar ocurre exactamente una vez.
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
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
        "fondos::runtime::native::runtime_ipc::operation_guard::tests::",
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
}
