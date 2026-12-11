//! Lanzar el proceso runtime: identidad única por lanzamiento (eventos y
//! estado propios), copia staged estable por contenido en
//! `%LOCALAPPDATA%\Mint\runtime\`, proceso detached y espera de la
//! confirmación de arranque. Al confirmar, deja el registro del
//! lanzamiento activo para que otro proceso pueda detenerlo (#14/#21).

use std::{
    io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use windows::{
    Win32::{
        Foundation::{
            CloseHandle, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, SetHandleInformation, WAIT_OBJECT_0,
            WAIT_TIMEOUT,
        },
        System::{
            Console::{GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE},
            Threading::CreateEventW,
        },
    },
    core::PCWSTR,
};

use super::{
    READY_EVENT_ENV, STATUS_ENV, STOP_EVENT_ENV, new_launch_id, ready_event_name, record,
    runtime_dir, stop::cleanup_orphans, to_io, wide,
};

pub fn start(video: &Path, runtime_arg: &str) -> io::Result<()> {
    // Limpieza conservadora de huérfanos de corridas anteriores (si el
    // runtime anterior sigue vivo, su staged está bloqueado y sobrevive).
    cleanup_orphans();

    let launch_id = new_launch_id();
    let ready_name = ready_event_name(&launch_id);
    let stop_name = super::stop_event_name(&launch_id);
    let name = wide(&ready_name);
    // SAFETY: `name` vive lo que dura la llamada; el handle devuelto pasa
    // a ser nuestro y se cierra tras wait_for_ready en el bloque de abajo.
    let ready = unsafe { CreateEventW(None, true, false, PCWSTR(name.as_ptr())).map_err(to_io)? };
    std::fs::create_dir_all(runtime_dir())?;
    let status_file = runtime_dir().join(format!("{launch_id}.status"));
    let _ = std::fs::remove_file(&status_file);
    let executable = stage_runtime_executable()?;
    clear_std_handle_inheritance();
    let mut child = match Command::new(&executable)
        .arg(runtime_arg)
        .arg(video)
        .env(STATUS_ENV, &status_file)
        .env(READY_EVENT_ENV, &ready_name)
        .env(STOP_EVENT_ENV, &stop_name)
        // El runtime es un proceso oculto y de vida larga: no debe heredar
        // los handles del padre, o quien lo lance con tuberías (pc shells,
        // terminales, tests con output()) esperaría EOF para siempre.
        // CREATE_NO_WINDOW y no DETACHED_PROCESS: con DETACHED, Windows
        // ignora los stdio de STARTUPINFO y el hijo hereda los del padre.
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            let _ = std::fs::remove_file(executable);
            return Err(error);
        }
    };
    let child_pid = child.id();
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
        let _ = std::fs::remove_file(&status_file);
        if status == "playing" {
            record::write_record(&record::LaunchRecord {
                launch_id,
                staged_exe: executable,
                status_file,
                pid: Some(child_pid),
            })?;
            return Ok(());
        }
        let _ = super::stop::signal_stop_named(&stop_name);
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

/// Quita la marca heredable a stdin/stdout/stderr de este proceso antes
/// de lanzar al runtime. Con `creation_flags`, Windows crea el hijo con
/// herencia de handles activada, y sin esto el runtime heredaría las
/// tuberías del llamante (terminal, `Command::output()`, shells) y las
/// mantendría abiertas por toda su vida, bloqueando a quien espera EOF.
/// No afecta lo que este proceso pueda seguir escribiendo en su salida.
fn clear_std_handle_inheritance() {
    for std_handle in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: GetStdHandle devuelve los handles estándar de este
        // proceso; SetHandleInformation solo les quita el flag INHERIT.
        unsafe {
            if let Ok(handle) = GetStdHandle(std_handle) {
                let _ = SetHandleInformation(handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0));
            }
        }
    }
}

fn stage_runtime_executable() -> io::Result<PathBuf> {
    ensure_staged_executable(&std::env::current_exe()?, &runtime_dir())
}

/// Copia estable por contenido: mismo binario → mismo destino
/// (`mint-runtime-<hash>.exe`), reutilizado sin recopy si ya existe con
/// el mismo tamaño. Distinto binario → nombre distinto, y el destino
/// nunca es el exe en desarrollo, así que recompilar con el video
/// activo no rompe al runtime en curso.
fn ensure_staged_executable(source: &Path, dir: &Path) -> io::Result<PathBuf> {
    use std::io::Read;

    std::fs::create_dir_all(dir)?;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut file = std::fs::File::open(source)?;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        for byte in &buffer[..read] {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    let destination = dir.join(format!("mint-runtime-{hash:016x}.exe"));
    let source_len = std::fs::metadata(source)?.len();
    if std::fs::metadata(&destination).is_ok_and(|meta| meta.len() == source_len) {
        return Ok(destination);
    }
    std::fs::copy(source, &destination)?;
    Ok(destination)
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
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

    fn fixture_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mint-stage-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn same_binary_reuses_the_same_staged_copy() {
        let dir = fixture_dir();
        let source = dir.join("mint.exe");
        std::fs::write(&source, b"binario-de-prueba").unwrap();

        let first = ensure_staged_executable(&source, &dir).unwrap();
        // Mismo largo, contenido distinto a propósito: si recopiara, el
        // contenido volvería al del source; si reutiliza, queda el sentinel.
        std::fs::write(&first, b"XXXXXXXXXXXXXX_XX").unwrap();
        let second = ensure_staged_executable(&source, &dir).unwrap();

        assert_eq!(first, second);
        assert_eq!(std::fs::read(&second).unwrap(), b"XXXXXXXXXXXXXX_XX");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn changed_binary_gets_a_different_staged_copy() {
        let dir = fixture_dir();
        let source = dir.join("mint.exe");
        std::fs::write(&source, b"version-uno").unwrap();
        let first = ensure_staged_executable(&source, &dir).unwrap();

        std::fs::write(&source, b"version-dos-distinta").unwrap();
        let second = ensure_staged_executable(&source, &dir).unwrap();

        assert_ne!(first, second);
        assert!(first.is_file() && second.is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn runtime_is_staged_as_a_separate_executable_copy() {
        let staged = stage_runtime_executable().unwrap();
        let current = std::env::current_exe().unwrap();
        assert_ne!(staged, current);
        assert!(staged.is_file());
        assert!(
            staged
                .parent()
                .is_some_and(|parent| parent.ends_with("runtime")),
            "el staged debe vivir en la carpeta runtime de Mint: {staged:?}"
        );
        let _ = std::fs::remove_file(staged);
    }
}
