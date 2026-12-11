//! Lanzar el proceso runtime: copia staged del .exe, proceso detached y
//! espera de la confirmación de arranque por evento + archivo de estado.

use std::{
    io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, WAIT_OBJECT_0, WAIT_TIMEOUT},
        System::Threading::CreateEventW,
    },
    core::PCWSTR,
};

use super::{READY_EVENT, STATUS_ENV, signal_stop, to_io, wide};

pub fn start(video: &Path, runtime_arg: &str) -> io::Result<()> {
    let name = wide(READY_EVENT);
    // SAFETY: `name` vive lo que dura la llamada; el handle devuelto pasa
    // a ser nuestro y se cierra tras wait_for_ready en el bloque de abajo.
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
    // SAFETY: `ready` es el handle creado arriba y aún no cerrado; se
    // cierra exactamente una vez, antes de cualquier retorno temprano.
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

fn stage_runtime_executable() -> io::Result<PathBuf> {
    let path =
        std::env::temp_dir().join(format!("mint-wallpaper-runtime-{}.exe", std::process::id()));
    std::fs::copy(std::env::current_exe()?, &path)?;
    Ok(path)
}

fn wait_for_ready(
    event: &windows::Win32::Foundation::HANDLE,
    child: &mut std::process::Child,
) -> io::Result<windows::Win32::Foundation::WAIT_EVENT> {
    for _ in 0..100 {
        // SAFETY: `event` es un handle prestado por `start`, válido hasta
        // que ese llamante lo cierra tras esta espera; acá no se cierra.
        let status = unsafe { windows::Win32::System::Threading::WaitForSingleObject(*event, 100) };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_is_staged_as_a_separate_executable_copy() {
        let staged = stage_runtime_executable().unwrap();
        let current = std::env::current_exe().unwrap();
        assert_ne!(staged, current);
        assert!(std::fs::metadata(&staged).unwrap().len() > 0);
        std::fs::remove_file(staged).unwrap();
    }
}
