//! Detener el runtime: señal de stop por evento, espera hasta que el
//! proceso salga y limpieza de las copias staged en %TEMP%.

use std::{io, thread, time::Duration};
use windows::{
    Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            EVENT_MODIFY_STATE, OpenEventW, SYNCHRONIZATION_ACCESS_RIGHTS, SetEvent,
        },
    },
    core::PCWSTR,
};

use super::{STOP_EVENT, to_io, wide};

pub fn signal_stop() -> io::Result<()> {
    let name = wide(STOP_EVENT);
    // SAFETY: `name` vive durante la llamada; el handle abierto se cierra
    // siempre antes de salir del bloque, haya o no evento que abrir.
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

fn wait_until_stopped() -> io::Result<()> {
    let name = wide(STOP_EVENT);
    for _ in 0..100 {
        // SAFETY: `name` vive durante cada apertura; cada handle abierto
        // se cierra en la rama Ok antes de seguir iterando.
        let event = unsafe {
            OpenEventW(
                SYNCHRONIZATION_ACCESS_RIGHTS(0x0010_0000),
                false,
                PCWSTR(name.as_ptr()),
            )
        };
        match event {
            Ok(handle) => {
                // SAFETY: handle recién abierto por nosotros en esta
                // iteración; se cierra una vez y no se usa después.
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
