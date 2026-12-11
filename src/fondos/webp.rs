use std::{
    io,
    path::{Path, PathBuf},
};

pub fn convert_to_bitmap(source: &Path) -> io::Result<PathBuf> {
    let bitmap = bitmap_path()?;
    let image = image::ImageReader::open(source)
        .and_then(|reader| reader.with_guessed_format())
        .map_err(|error| io::Error::other(format!("no se pudo leer el WebP: {error}")))?
        .decode()
        .map_err(|error| io::Error::other(format!("no se pudo decodificar el WebP: {error}")))?;
    std::fs::create_dir_all(bitmap.parent().unwrap_or_else(|| Path::new(".")))?;
    image
        .save_with_format(&bitmap, image::ImageFormat::Bmp)
        .map_err(|error| io::Error::other(format!("no se pudo guardar la imagen WebP: {error}")))?;
    Ok(bitmap)
}

fn bitmap_path() -> io::Result<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    Ok(root
        .join("Mint")
        .join("wallpapers")
        .join("current-webp.bmp"))
}
