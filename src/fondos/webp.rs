use std::{
    io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const BITMAP_PREFIX: &str = "current-webp";

pub fn convert_to_bitmap(source: &Path) -> io::Result<PathBuf> {
    let bitmap = bitmap_path();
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

/// Borra los BMP de conversiones anteriores, salvo `keep` (el que acaba de
/// aplicarse como fondo). Se llama solo despues de aplicar el nuevo, para no
/// borrar la imagen que Windows todavia usa si algo falla.
pub fn remove_stale_bitmaps(keep: &Path) {
    let Some(folder) = keep.parent() else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_bitmap = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("bmp"))
            && path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(BITMAP_PREFIX));
        if is_bitmap && path != keep {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Cada conversion usa un nombre distinto: si la ruta fuera siempre la misma,
/// Windows podria no refrescar el fondo al aplicar otro WebP.
fn bitmap_path() -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    bitmap_folder().join(format!(
        "{BITMAP_PREFIX}-{}-{stamp}.bmp",
        std::process::id()
    ))
}

fn bitmap_folder() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Mint")
        .join("wallpapers")
}
