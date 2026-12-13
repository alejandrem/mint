//! Modo de ajuste del video de fondo y geometría pura src/dst.
//!
//! Cuatro modos deterministas (nada de "automático" del renderer):
//! - `Stretch`: llena la pantalla deformando el aspecto.
//! - `Fill`: llena la pantalla recortando el exceso, sin deformar.
//! - `Fit`: video entero visible, escalado sin deformar, con barras.
//! - `Center`: tamaño original 1:1 centrado (recorta si es más grande).

use std::{fs, io, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FitMode {
    Stretch,
    #[default]
    Fill,
    Fit,
    Center,
}

impl FitMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Stretch => "stretch",
            Self::Fill => "fill",
            Self::Fit => "fit",
            Self::Center => "center",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "stretch" => Some(Self::Stretch),
            "fill" => Some(Self::Fill),
            "fit" => Some(Self::Fit),
            "center" => Some(Self::Center),
            _ => None,
        }
    }

    /// Parsea comandos `wallpaper-stretch`, `wallpaper-fill`, etc.
    pub fn parse_command(command: &str) -> Option<Self> {
        Self::parse(command.strip_prefix("wallpaper-")?)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    fn wh(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }
}

/// Rectángulos (origen en el video, destino en la pantalla) para un modo.
/// Función pura: se testea sin monitores ni hardware.
pub fn compute_rects(
    video_w: u32,
    video_h: u32,
    screen_w: u32,
    screen_h: u32,
    mode: FitMode,
) -> (Rect, Rect) {
    let (vw, vh) = (f64::from(video_w.max(1)), f64::from(video_h.max(1)));
    let (sw, sh) = (f64::from(screen_w.max(1)), f64::from(screen_h.max(1)));
    let full_src = Rect {
        left: 0,
        top: 0,
        right: i32::try_from(video_w).unwrap_or(i32::MAX),
        bottom: i32::try_from(video_h).unwrap_or(i32::MAX),
    };
    let full_dst = Rect {
        left: 0,
        top: 0,
        right: i32::try_from(screen_w).unwrap_or(i32::MAX),
        bottom: i32::try_from(screen_h).unwrap_or(i32::MAX),
    };

    match mode {
        FitMode::Stretch => (full_src, full_dst),
        FitMode::Fit => {
            let scale = (sw / vw).min(sh / vh);
            let width = (vw * scale).round() as i32;
            let height = (vh * scale).round() as i32;
            let x = (i32::try_from(screen_w).unwrap_or(i32::MAX) - width) / 2;
            let y = (i32::try_from(screen_h).unwrap_or(i32::MAX) - height) / 2;
            (full_src, Rect::wh(x, y, width, height))
        }
        FitMode::Fill => {
            let video_ar = vw / vh;
            let screen_ar = sw / sh;
            let src = if video_ar > screen_ar {
                let crop_w = (vh * screen_ar).round() as i32;
                let x = (i32::try_from(video_w).unwrap_or(i32::MAX) - crop_w) / 2;
                Rect::wh(x, 0, crop_w, i32::try_from(video_h).unwrap_or(i32::MAX))
            } else {
                let crop_h = (vw / screen_ar).round() as i32;
                let y = (i32::try_from(video_h).unwrap_or(i32::MAX) - crop_h) / 2;
                Rect::wh(0, y, i32::try_from(video_w).unwrap_or(i32::MAX), crop_h)
            };
            (src, full_dst)
        }
        FitMode::Center => {
            // 1:1 sin escalar: tamaño visible = min(video, pantalla) por
            // eje, centrado en origen y destino (recorta lo que sobre).
            let width = i32::try_from(video_w.min(screen_w)).unwrap_or(i32::MAX);
            let height = i32::try_from(video_h.min(screen_h)).unwrap_or(i32::MAX);
            let sx = (i32::try_from(video_w).unwrap_or(i32::MAX) - width) / 2;
            let sy = (i32::try_from(video_h).unwrap_or(i32::MAX) - height) / 2;
            let dx = (i32::try_from(screen_w).unwrap_or(i32::MAX) - width) / 2;
            let dy = (i32::try_from(screen_h).unwrap_or(i32::MAX) - height) / 2;
            (
                Rect::wh(sx, sy, width, height),
                Rect::wh(dx, dy, width, height),
            )
        }
    }
}

/// Rect que debe ocupar la ventana hija del video dentro del host por
/// modo. En Fill el rect desborda el host y Windows lo recorta al área
/// cliente (ese es el recorte); en Center va a tamaño nativo centrado.
/// Por construcción, el aspecto del rect hijo siempre es el del video
/// excepto en Stretch, así el renderer interno no deforma en Fit/Fill/
/// Center sin importar cómo presente por dentro.
pub fn child_rect(mode: FitMode, vw: u32, vh: u32, sw: u32, sh: u32) -> Rect {
    let (vw, vh) = (f64::from(vw.max(1)), f64::from(vh.max(1)));
    let (sw, sh) = (f64::from(sw.max(1)), f64::from(sh.max(1)));
    match mode {
        FitMode::Stretch => Rect::wh(0, 0, sw as i32, sh as i32),
        FitMode::Fill => {
            let scale = (sw / vw).max(sh / vh);
            let width = (vw * scale).round() as i32;
            let height = (vh * scale).round() as i32;
            Rect::wh(
                (sw as i32 - width) / 2,
                (sh as i32 - height) / 2,
                width,
                height,
            )
        }
        FitMode::Fit => compute_rects(vw as u32, vh as u32, sw as u32, sh as u32, FitMode::Fit).1,
        FitMode::Center => Rect::wh(
            (sw as i32 - vw as i32) / 2,
            (sh as i32 - vh as i32) / 2,
            vw as i32,
            vh as i32,
        ),
    }
}

fn mode_path() -> std::path::PathBuf {
    crate::miniconsultas::bateria::mint_config_dir().join("wallpaper-mode.txt")
}

pub fn load_mode() -> FitMode {
    load_mode_at(&mode_path())
}

fn load_mode_at(path: &Path) -> FitMode {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| FitMode::parse(text.trim()))
        .unwrap_or_default()
}

pub fn save_mode(mode: FitMode) -> io::Result<()> {
    save_mode_at(&mode_path(), mode)
}

fn save_mode_at(path: &Path, mode: FitMode) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, mode.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stretch_fills_deforming() {
        let (src, dst) = compute_rects(720, 720, 1920, 1080, FitMode::Stretch);
        assert_eq!((src.left, src.top, src.right, src.bottom), (0, 0, 720, 720));
        assert_eq!(
            (dst.left, dst.top, dst.right, dst.bottom),
            (0, 0, 1920, 1080)
        );
    }

    #[test]
    fn fit_shows_everything_with_bars() {
        let (src, dst) = compute_rects(720, 720, 1920, 1080, FitMode::Fit);
        assert_eq!((src.left, src.top, src.right, src.bottom), (0, 0, 720, 720));
        // Escala para llenar el alto (1080) y centra: quedan franjas laterales.
        assert_eq!(
            (dst.left, dst.top, dst.right, dst.bottom),
            (420, 0, 1500, 1080)
        );
    }

    #[test]
    fn fill_crops_excess_without_bars_or_deformation() {
        let (src, dst) = compute_rects(720, 720, 1920, 1080, FitMode::Fill);
        // Recorta alto centrado: 720x405 visibles de los 720x720.
        assert_eq!(
            (src.left, src.top, src.right, src.bottom),
            (0, 157, 720, 562)
        );
        assert_eq!(
            (dst.left, dst.top, dst.right, dst.bottom),
            (0, 0, 1920, 1080)
        );
    }

    #[test]
    fn center_keeps_native_size() {
        let (src, dst) = compute_rects(720, 720, 1920, 1080, FitMode::Center);
        assert_eq!((src.left, src.top, src.right, src.bottom), (0, 0, 720, 720));
        assert_eq!(
            (dst.left, dst.top, dst.right, dst.bottom),
            (600, 180, 1320, 900)
        );
    }

    #[test]
    fn center_crops_when_video_is_bigger_than_screen() {
        let (src, dst) = compute_rects(2000, 1000, 1920, 1080, FitMode::Center);
        assert_eq!(
            (src.left, src.top, src.right, src.bottom),
            (40, 0, 1960, 1000)
        );
        assert_eq!(
            (dst.left, dst.top, dst.right, dst.bottom),
            (0, 40, 1920, 1040)
        );
    }

    #[test]
    fn commands_and_names_parse() {
        assert_eq!(
            FitMode::parse_command("wallpaper-stretch"),
            Some(FitMode::Stretch)
        );
        assert_eq!(
            FitMode::parse_command("wallpaper-fill"),
            Some(FitMode::Fill)
        );
        assert_eq!(FitMode::parse_command("wallpaper-fit"), Some(FitMode::Fit));
        assert_eq!(
            FitMode::parse_command("wallpaper-center"),
            Some(FitMode::Center)
        );
        assert_eq!(FitMode::parse_command("wallpaper-bat-50"), None);
        assert_eq!(FitMode::parse_command("wallpaper-status"), None);
        assert_eq!(FitMode::parse_command("wallpaper"), None);
        for mode in [
            FitMode::Stretch,
            FitMode::Fill,
            FitMode::Fit,
            FitMode::Center,
        ] {
            assert_eq!(FitMode::parse(mode.name()), Some(mode));
        }
    }

    #[test]
    fn child_rect_fill_overflows_and_center_keeps_native_size() {
        let fill = child_rect(FitMode::Fill, 720, 720, 1920, 1080);
        assert_eq!(
            (fill.left, fill.top, fill.right, fill.bottom),
            (0, -420, 1920, 1500)
        );
        let center = child_rect(FitMode::Center, 720, 720, 1920, 1080);
        assert_eq!(
            (center.left, center.top, center.right, center.bottom),
            (600, 180, 1320, 900)
        );
        let fit = child_rect(FitMode::Fit, 720, 720, 1920, 1080);
        assert_eq!(
            (fit.left, fit.top, fit.right, fit.bottom),
            (420, 0, 1500, 1080)
        );
        let stretch = child_rect(FitMode::Stretch, 720, 720, 1920, 1080);
        assert_eq!(
            (stretch.left, stretch.top, stretch.right, stretch.bottom),
            (0, 0, 1920, 1080)
        );
    }

    #[test]
    fn mode_roundtrips_through_file() {
        let dir = std::env::temp_dir().join(format!("mint-mode-{}", std::process::id()));
        let path = dir.join("wallpaper-mode.txt");
        save_mode_at(&path, FitMode::Center).unwrap();
        assert_eq!(load_mode_at(&path), FitMode::Center);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_mode_file_defaults_to_fill() {
        assert_eq!(
            load_mode_at(Path::new("no-existe-wallpaper-mode.txt")),
            FitMode::Fill
        );
    }
}
