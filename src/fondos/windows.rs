use std::{io, path::Path};

pub fn apply(path: impl AsRef<Path>) -> io::Result<()> {
    let file = path.as_ref();
    if !file.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "no existe el archivo",
        ));
    }
    media_kind(file)?;
    apply_with_operation_lock(
        file,
        &mut WindowsTarget,
        super::runtime::lock_wallpaper_operation,
    )
}

fn apply_with_operation_lock<T, G>(
    file: &Path,
    target: &mut T,
    acquire: impl FnOnce() -> io::Result<G>,
) -> io::Result<()>
where
    T: WallpaperTarget,
{
    with_wallpaper_operation_lock(acquire, || apply_with(file, target))
}

fn restore_with_operation_lock<T, G>(
    target: &mut T,
    acquire: impl FnOnce() -> io::Result<G>,
) -> io::Result<()>
where
    T: WallpaperTarget,
{
    with_wallpaper_operation_lock(acquire, || restore_with(target))
}

fn with_wallpaper_operation_lock<G>(
    acquire: impl FnOnce() -> io::Result<G>,
    operation: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let _operation_lock = acquire()?;
    operation()
}

pub fn restore() -> io::Result<()> {
    restore_with_operation_lock(&mut WindowsTarget, super::runtime::lock_wallpaper_operation)
}

pub fn restore_with(target: &mut impl WallpaperTarget) -> io::Result<()> {
    target.restore_live()
}

pub trait WallpaperTarget {
    fn restore_live(&mut self) -> io::Result<()>;
    fn set_image(&mut self, path: &Path) -> io::Result<()>;
    fn set_web_image(&mut self, path: &Path) -> io::Result<()>;
    fn set_video(&mut self, path: &Path) -> io::Result<()>;
}

struct WindowsTarget;

impl WallpaperTarget for WindowsTarget {
    fn restore_live(&mut self) -> io::Result<()> {
        super::runtime::stop_if_running()?;
        super::runtime::clear_video_wallpaper();
        Ok(())
    }
    fn set_image(&mut self, path: &Path) -> io::Result<()> {
        set_static_image(path)
    }
    fn set_web_image(&mut self, path: &Path) -> io::Result<()> {
        let bitmap = super::webp::convert_to_bitmap(path)?;
        set_static_image(&bitmap)?;
        super::webp::remove_stale_bitmaps(&bitmap);
        Ok(())
    }
    fn set_video(&mut self, path: &Path) -> io::Result<()> {
        super::runtime::start(path)?;
        super::runtime::save_video_wallpaper(path)
    }
}

pub fn apply_with(path: impl AsRef<Path>, target: &mut impl WallpaperTarget) -> io::Result<()> {
    let file = path.as_ref();
    if !file.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "no existe el archivo",
        ));
    }
    let absolute = std::path::absolute(file)?;
    let kind = media_kind(&absolute)?;
    target.restore_live()?;
    match kind {
        MediaKind::Image => target.set_image(&absolute),
        MediaKind::WebImage => target.set_web_image(&absolute),
        MediaKind::Video => target.set_video(&absolute),
    }
}

fn media_kind(path: &Path) -> io::Result<MediaKind> {
    use crate::formatos::MediaSignature;

    // La firma manda sobre la extensión: un video válido con otra
    // extensión se rutea por su contenido, y un texto renombrado se
    // rechaza aquí, antes de detener el fondo vivo (ver apply_with).
    if let Some(kind) = crate::formatos::detect_media(path) {
        return Ok(match kind {
            MediaSignature::Image => MediaKind::Image,
            MediaSignature::WebImage => MediaKind::WebImage,
            MediaSignature::Video => MediaKind::Video,
        });
    }
    let ext = crate::formatos::extension_of(path);
    if is_image(&ext) || ext == "webp" || is_video(&ext) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("archivo renombrado a {ext}: intenta con otro archivo"),
        ));
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        "formato de fondo no compatible",
    ))
}

fn is_image(ext: &str) -> bool {
    ["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff"]
        .iter()
        .any(|v| ext.eq_ignore_ascii_case(v))
}

fn is_video(ext: &str) -> bool {
    ["mp4", "m4v", "mov", "webm", "avi", "wmv"]
        .iter()
        .any(|v| ext.eq_ignore_ascii_case(v))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Image,
    WebImage,
    Video,
}

/// Excepción documentada fuera de `fondos/runtime/`: único `unsafe` de
/// este archivo. Aplica el fondo estático con la API de Windows.
#[cfg(windows)]
fn set_static_image(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
    };
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: `wide` es un buffer propio, terminado en nulo, que vive lo
    // que dura la llamada; SystemParametersInfoW copia la ruta de forma
    // síncrona y no retiene el puntero.
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_mut_ptr().cast()),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    }
    .map_err(|error| io::Error::other(error.to_string()))
}

#[cfg(not(windows))]
fn set_static_image(_: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "fondos nativos disponibles solo en Windows",
    ))
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
