use std::{fs, io, path::PathBuf};

/// Umbral por defecto si el usuario nunca configuró uno: pausar el fondo
/// animado cuando la batería llega al 20% y no hay CA conectado.
pub const DEFAULT_THRESHOLD_PERCENT: u8 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatteryStatus {
    /// `Some(true)` = CA conectado, `Some(false)` = funcionando con batería,
    /// `None` = Windows no lo reporta (255).
    pub ac_line: Option<bool>,
    /// Porcentaje 0..=100, o `None` si Windows no lo reporta (255: sin
    /// batería o desconocido).
    pub percent: Option<u8>,
    pub charging: bool,
    pub no_battery: bool,
}

/// Lee el estado de la batería con `GetSystemPowerStatus` (Windows).
/// En otras plataformas devuelve `Unsupported`.
pub fn read() -> io::Result<BatteryStatus> {
    #[cfg(windows)]
    {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

        let mut status = SYSTEM_POWER_STATUS::default();
        // SAFETY: `status` es una struct local válida; la API solo escribe
        // en ella y no retiene el puntero. Excepción documentada: el lector
        // de batería vive en miniconsultas, fuera de fondos/runtime/.
        unsafe { GetSystemPowerStatus(&mut status) }
            .map_err(|error| io::Error::other(error.to_string()))?;
        let ac_line = match status.ACLineStatus {
            1 => Some(true),
            0 => Some(false),
            _ => None,
        };
        let percent = (status.BatteryLifePercent <= 100).then_some(status.BatteryLifePercent);
        Ok(BatteryStatus {
            ac_line,
            percent,
            charging: status.BatteryFlag & 8 != 0,
            no_battery: status.BatteryFlag & 128 != 0,
        })
    }
    #[cfg(not(windows))]
    {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "batería disponible solo en Windows",
        ))
    }
}

pub fn format_status(status: &BatteryStatus) -> String {
    match status.percent {
        Some(percent) => {
            let source = match status.ac_line {
                Some(true) => "CA conectado",
                Some(false) => "con batería",
                None => "estado de CA desconocido",
            };
            let suffix = if status.charging { " (cargando)" } else { "" };
            format!("Batería: {percent}% — {source}{suffix}")
        }
        None => {
            if status.no_battery {
                "Batería: sin batería detectada (solo CA)".to_string()
            } else {
                "Batería: nivel no disponible".to_string()
            }
        }
    }
}

/// Umbral de pausa del fondo animado: pausar solo sin CA y con la batería
/// en o por debajo del umbral. Un umbral de 0 desactiva la pausa por batería.
pub fn should_pause(status: Option<&BatteryStatus>, threshold_percent: u8) -> bool {
    if threshold_percent == 0 {
        return false;
    }
    status.is_some_and(|status| {
        status.ac_line == Some(false)
            && status
                .percent
                .is_some_and(|percent| percent <= threshold_percent)
    })
}

pub fn load_threshold() -> u8 {
    load_threshold_from(&threshold_path())
}

fn load_threshold_from(path: &std::path::Path) -> u8 {
    fs::read_to_string(path)
        .map(|text| parse_threshold(&text))
        .unwrap_or(DEFAULT_THRESHOLD_PERCENT)
}

fn parse_threshold(text: &str) -> u8 {
    text.trim()
        .parse::<u16>()
        .ok()
        .and_then(|value| u8::try_from(value).ok())
        .filter(|value| *value <= 100)
        .unwrap_or(DEFAULT_THRESHOLD_PERCENT)
}

pub fn save_threshold(percent: u8) -> io::Result<()> {
    save_threshold_to(&threshold_path(), percent)
}

fn save_threshold_to(path: &std::path::Path, percent: u8) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, percent.to_string())
}

fn threshold_path() -> PathBuf {
    mint_config_dir().join("wallpaper-bat-threshold.txt")
}

pub fn mint_config_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Mint")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn status(ac_line: Option<bool>, percent: Option<u8>) -> BatteryStatus {
        BatteryStatus {
            ac_line,
            percent,
            charging: false,
            no_battery: percent.is_none(),
        }
    }

    #[test]
    fn pauses_at_or_below_threshold_without_ac() {
        let at_threshold = status(Some(false), Some(50));
        assert!(should_pause(Some(&at_threshold), 50));
        let below = status(Some(false), Some(49));
        assert!(should_pause(Some(&below), 50));
    }

    #[test]
    fn resumes_when_threshold_drops_below_current_percent() {
        // Pausado al 49% con umbral 50; al bajar el umbral a 20 se reanuda.
        let current = status(Some(false), Some(49));
        assert!(!should_pause(Some(&current), 20));
    }

    #[test]
    fn never_pauses_on_ac_unknown_ac_or_without_percent() {
        assert!(!should_pause(Some(&status(Some(true), Some(10))), 50));
        assert!(!should_pause(Some(&status(None, Some(10))), 50));
        assert!(!should_pause(Some(&status(Some(false), None)), 50));
        assert!(!should_pause(None, 50));
    }

    #[test]
    fn threshold_zero_disables_battery_pause() {
        assert!(!should_pause(Some(&status(Some(false), Some(0))), 0));
    }

    #[test]
    fn format_status_covers_percent_charging_and_missing_battery() {
        let mut charging = status(Some(true), Some(90));
        charging.charging = true;
        assert_eq!(
            format_status(&charging),
            "Batería: 90% — CA conectado (cargando)"
        );
        assert_eq!(
            format_status(&status(Some(false), Some(49))),
            "Batería: 49% — con batería"
        );
        assert_eq!(
            format_status(&status(Some(true), None)),
            "Batería: sin batería detectada (solo CA)"
        );
    }

    #[test]
    fn parse_threshold_accepts_valid_and_falls_back_to_default() {
        assert_eq!(parse_threshold("50"), 50);
        assert_eq!(parse_threshold(" 0\n"), 0);
        assert_eq!(parse_threshold("100"), 100);
        assert_eq!(parse_threshold("101"), DEFAULT_THRESHOLD_PERCENT);
        assert_eq!(parse_threshold("abc"), DEFAULT_THRESHOLD_PERCENT);
        assert_eq!(parse_threshold(""), DEFAULT_THRESHOLD_PERCENT);
    }

    #[test]
    fn saved_threshold_roundtrips_through_file() {
        static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "mint-bateria-{}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ));
        save_threshold_to(&path, 50).unwrap();
        assert_eq!(load_threshold_from(&path), 50);
        save_threshold_to(&path, 20).unwrap();
        assert_eq!(load_threshold_from(&path), 20);
        let _ = fs::remove_file(path);
    }
}
