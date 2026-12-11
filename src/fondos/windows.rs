use std::{io, path::Path};

pub fn apply(path: impl AsRef<Path>) -> io::Result<()> {
    apply_with(path, &mut WindowsTarget)
}

pub fn restore() -> io::Result<()> {
    restore_with(&mut WindowsTarget)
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
        super::runtime::stop_if_running()
    }
    fn set_image(&mut self, path: &Path) -> io::Result<()> {
        set_static_image(path)
    }
    fn set_web_image(&mut self, path: &Path) -> io::Result<()> {
        let bitmap = super::webp::convert_to_bitmap(path)?;
        set_static_image(&bitmap)
    }
    fn set_video(&mut self, path: &Path) -> io::Result<()> {
        super::runtime::start(path)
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
    match media_kind(file)? {
        MediaKind::Image => apply_image(file, target),
        MediaKind::WebImage => apply_web_image(file, target),
        MediaKind::Video => apply_video(file, target),
    }
}

fn apply_video(file: &Path, target: &mut impl WallpaperTarget) -> io::Result<()> {
    target.restore_live()?;
    target.set_video(file)
}

fn apply_image(file: &Path, target: &mut impl WallpaperTarget) -> io::Result<()> {
    target.restore_live()?;
    target.set_image(file)
}

fn apply_web_image(file: &Path, target: &mut impl WallpaperTarget) -> io::Result<()> {
    target.restore_live()?;
    target.set_web_image(file)
}

fn media_kind(path: &Path) -> io::Result<MediaKind> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if is_image(ext) {
        return Ok(MediaKind::Image);
    }
    if ext.eq_ignore_ascii_case("webp") {
        return Ok(MediaKind::WebImage);
    }
    if is_video(ext) {
        return Ok(MediaKind::Video);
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
    ["mp4", "m4v", "mov", "mkv", "webm", "avi", "wmv"]
        .iter()
        .any(|v| ext.eq_ignore_ascii_case(v))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Image,
    WebImage,
    Video,
}

#[cfg(windows)]
fn set_static_image(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
    };
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide.as_ptr() as *mut _,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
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
