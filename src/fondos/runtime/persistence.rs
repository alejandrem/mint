//! Persistencia del fondo en video tras reiniciar: último video aplicado
//! en `%LOCALAPPDATA%\Mint\` + entrada en `HKCU\...\Run` que relanza el
//! runtime al iniciar sesión. El registro es lo único con `unsafe`: cada
//! llave abierta se cierra en el mismo ámbito.

use std::{fs, io, path::Path, path::PathBuf};

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE_NAME: &str = "MintWallpaper";

fn last_video_path() -> PathBuf {
    crate::miniconsultas::bateria::mint_config_dir().join("last-video-wallpaper.txt")
}

/// Guarda el video como fondo persistente y registra el arranque con Windows
/// para relanzarlo tras reiniciar. Best-effort en no-Windows (no-op).
pub fn save_video_wallpaper(video: &Path) -> io::Result<()> {
    write_video_file(&last_video_path(), video)?;
    register_autostart()
}

fn write_video_file(path: &Path, video: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, video.display().to_string())
}

/// Borra el video persistido y la entrada de autostart. No falla si no
/// existía nada guardado.
pub fn clear_video_wallpaper() {
    let _ = fs::remove_file(last_video_path());
    unregister_autostart();
}

pub fn load_video_wallpaper() -> Option<PathBuf> {
    read_video_file(&last_video_path())
}

fn read_video_file(path: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(path).ok()?;
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
}

/// Valor actual de la entrada de autostart en `HKCU\...\Run`, si existe.
/// Es lo que se ejecuta al iniciar sesión para restaurar el fondo.
pub fn autostart_status() -> Option<String> {
    #[cfg(windows)]
    {
        autostart_status_windows()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
fn open_run_key(
    access: windows::Win32::System::Registry::REG_SAM_FLAGS,
) -> io::Result<windows::Win32::System::Registry::HKEY> {
    use windows::{
        Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, RegOpenKeyExW},
        core::PCWSTR,
    };

    let mut key = HKEY::default();
    let subkey = wide(RUN_SUBKEY);
    // SAFETY: `subkey` y `key` son locales que viven durante la llamada
    // síncrona; si abre, la ownership del handle pasa al llamante.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            access,
            &mut key,
        )
    };
    opened.ok().map_err(io::Error::other)?;
    Ok(key)
}

#[cfg(windows)]
fn autostart_status_windows() -> Option<String> {
    use windows::{
        Win32::System::Registry::{KEY_QUERY_VALUE, REG_SZ, RegCloseKey, RegQueryValueExW},
        core::PCWSTR,
    };

    let key = open_run_key(KEY_QUERY_VALUE).ok()?;
    let name = wide(RUN_VALUE_NAME);
    let mut value_type = windows::Win32::System::Registry::REG_VALUE_TYPE::default();
    let mut buffer = vec![0u8; 1024];
    let mut size = buffer.len() as u32;
    // SAFETY: buffers locales vivos durante la consulta; `size` entra con
    // el capacidad del buffer y la API nunca escribe más allá de él. La
    // llave se cierra justo después, haya o no error en la consulta.
    let result = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut value_type),
            Some(buffer.as_mut_ptr()),
            Some(&mut size),
        )
    };
    // SAFETY: es la llave abierta por open_run_key, aún sin cerrar.
    let _ = unsafe { RegCloseKey(key) };
    if result.is_err() {
        return None;
    }
    if value_type != REG_SZ {
        return None;
    }
    buffer.truncate(size as usize);
    let units: Vec<u16> = buffer
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    let text = String::from_utf16_lossy(&units);
    let trimmed = text.trim_end_matches('\0').trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

#[cfg(windows)]
fn register_autostart() -> io::Result<()> {
    use windows::{
        Win32::System::Registry::{KEY_SET_VALUE, REG_SZ, RegCloseKey, RegSetValueExW},
        core::PCWSTR,
    };

    let exe = std::env::current_exe()?;
    let data = wide(&format!("\"{}\" __restore-last-wallpaper", exe.display()));
    // SAFETY: `data` es un Vec<u16> vivo cuyo largo en bytes es exactamente
    // len*2; la rebanada solo se usa en la llamada síncrona de abajo.
    let bytes = unsafe {
        std::slice::from_raw_parts(
            data.as_ptr().cast::<u8>(),
            data.len() * std::mem::size_of::<u16>(),
        )
    };
    let key = open_run_key(KEY_SET_VALUE)?;
    let name = wide(RUN_VALUE_NAME);
    // SAFETY: llave abierta por open_run_key, aún sin cerrar; `name` y
    // `bytes` son buffers locales vivos durante la llamada síncrona.
    let result = unsafe { RegSetValueExW(key, PCWSTR(name.as_ptr()), 0, REG_SZ, Some(bytes)) }
        .ok()
        .map_err(io::Error::other);
    // SAFETY: es la misma llave de open_run_key, se cierra una sola vez.
    let _ = unsafe { RegCloseKey(key) };
    result
}

#[cfg(windows)]
fn unregister_autostart() {
    use windows::{
        Win32::System::Registry::{KEY_SET_VALUE, RegCloseKey, RegDeleteValueW},
        core::PCWSTR,
    };

    if let Ok(key) = open_run_key(KEY_SET_VALUE) {
        let name = wide(RUN_VALUE_NAME);
        // SAFETY: llave abierta por open_run_key y buffer local vivo
        // durante el borrado síncrono del valor.
        let _ = unsafe { RegDeleteValueW(key, PCWSTR(name.as_ptr())) };
        // SAFETY: es la misma llave de open_run_key, se cierra una vez.
        let _ = unsafe { RegCloseKey(key) };
    }
}

#[cfg(not(windows))]
fn register_autostart() -> io::Result<()> {
    Ok(())
}

#[cfg(not(windows))]
fn unregister_autostart() {}

#[cfg(windows)]
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

    fn fixture_path() -> PathBuf {
        std::env::temp_dir().join(format!(
            "mint-persistence-{}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn saved_video_path_roundtrips() {
        let path = fixture_path();
        let video = Path::new(r"C:\videos\animacion3.mp4");
        write_video_file(&path, video).unwrap();
        assert_eq!(read_video_file(&path), Some(video.to_path_buf()));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn missing_or_empty_file_has_no_saved_video() {
        let path = fixture_path();
        assert_eq!(read_video_file(&path), None);
        fs::write(&path, "  \n").unwrap();
        assert_eq!(read_video_file(&path), None);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn saving_twice_overwrites_the_previous_video() {
        let path = fixture_path();
        write_video_file(&path, Path::new(r"C:\videos\viejo.mp4")).unwrap();
        write_video_file(&path, Path::new(r"C:\videos\nuevo.mp4")).unwrap();
        assert_eq!(
            read_video_file(&path),
            Some(PathBuf::from(r"C:\videos\nuevo.mp4"))
        );
        let _ = fs::remove_file(path);
    }
}
