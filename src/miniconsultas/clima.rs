//! Clima actual desde Open-Meteo (sin API key) vía WinHTTP nativo.
//! Windows no tiene API de clima: esta es la única consulta de
//! miniconsultas que sale de la máquina. Ubicación: archivo
//! `%LOCALAPPDATA%\Mint\clima-ubicacion.txt` con `lat,lon`, o
//! geolocalización por IP. Sin red hay caché del último clima bueno.

use std::{fs, io, path::PathBuf};

use super::bateria::mint_config_dir;

#[derive(Clone, Debug, PartialEq)]
pub struct ClimaActual {
    pub temperatura_c: f64,
    pub humedad_pct: u32,
    pub codigo: i32,
    pub viento_kmh: f64,
}

/// Consulta el clima y devuelve la línea lista para imprimir. Si la red
/// falla pero hay caché, devuelve la línea cacheada marcada `(cache)`.
pub fn consultar() -> io::Result<String> {
    let coords = ubicacion().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "sin ubicación configurada: crea clima-ubicacion.txt con lat,lon en la carpeta Mint de LOCALAPPDATA o revisa tu conexión",
        )
    })?;
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,relative_humidity_2m,weather_code,wind_speed_10m",
        coords.0, coords.1
    );
    match http_get(&url).and_then(|text| parse_clima(&text)) {
        Ok(actual) => {
            let line = formatear(&actual);
            let _ = fs::write(cache_path(), &line);
            Ok(format!("Clima: {line}"))
        }
        Err(error) => match fs::read_to_string(cache_path()) {
            Ok(cached) if !cached.trim().is_empty() => {
                Ok(format!("Clima (cache): {}", cached.trim()))
            }
            _ => Err(error),
        },
    }
}

fn ubicacion() -> Option<(f64, f64)> {
    if let Ok(text) = fs::read_to_string(config_path())
        && let Some(coords) = parse_coordenadas(&text)
    {
        return Some(coords);
    }
    let json = http_get("http://ip-api.com/json/").ok()?;
    let lat = numero(&json, "lat")?;
    let lon = numero(&json, "lon")?;
    Some((lat, lon))
}

fn config_path() -> PathBuf {
    mint_config_dir().join("clima-ubicacion.txt")
}

fn cache_path() -> PathBuf {
    mint_config_dir().join("clima-cache.txt")
}

fn parse_coordenadas(text: &str) -> Option<(f64, f64)> {
    let (lat, lon) = text.trim().split_once(',')?;
    let lat: f64 = lat.trim().parse().ok()?;
    let lon: f64 = lon.trim().parse().ok()?;
    if (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon) {
        Some((lat, lon))
    } else {
        None
    }
}

pub fn parse_clima(json: &str) -> io::Result<ClimaActual> {
    let temperatura_c = numero(json, "temperature_2m").ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "respuesta del clima sin campo temperature_2m: {}",
                &json[..json.len().min(200)]
            ),
        )
    })?;
    let humedad_pct =
        numero(json, "relative_humidity_2m").ok_or_else(|| invalid("relative_humidity_2m"))? as u32;
    let codigo = numero(json, "weather_code").ok_or_else(|| invalid("weather_code"))? as i32;
    let viento_kmh = numero(json, "wind_speed_10m").unwrap_or(0.0);
    Ok(ClimaActual {
        temperatura_c,
        humedad_pct,
        codigo,
        viento_kmh,
    })
}

fn invalid(field: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("respuesta del clima sin campo {field}"),
    )
}

fn numero(json: &str, key: &str) -> Option<f64> {
    // La respuesta repite las claves en `current_units` con valores de
    // texto ("°C"); hay que quedarse con la aparición numérica.
    let marker = format!("\"{key}\":");
    let mut search_from = 0;
    while let Some(found) = json[search_from..].find(&marker) {
        let start = search_from + found + marker.len();
        let tail = json[start..].trim_start();
        let end = tail
            .find(|ch: char| !(ch.is_ascii_digit() || ch == '-' || ch == '.'))
            .unwrap_or(tail.len());
        if end > 0
            && let Ok(value) = tail[..end].parse()
        {
            return Some(value);
        }
        search_from = start;
    }
    None
}

pub fn formatear(actual: &ClimaActual) -> String {
    format!(
        "{:.1} °C, {}, humedad {}%, viento {} km/h",
        actual.temperatura_c,
        descripcion_codigo(actual.codigo),
        actual.humedad_pct,
        formatear_numero(actual.viento_kmh)
    )
}

fn formatear_numero(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{}", value as i64)
    } else {
        format!("{value:.1}")
    }
}

pub fn descripcion_codigo(codigo: i32) -> String {
    let text = match codigo {
        0 => "Despejado",
        1 => "Mayormente despejado",
        2 => "Parcialmente nublado",
        3 => "Nublado",
        45 | 48 => "Niebla",
        51 | 53 | 55 => "Llovizna",
        56 | 57 => "Llovizna helada",
        61 | 63 | 65 => "Lluvia",
        66 | 67 => "Lluvia helada",
        71 | 73 | 75 => "Nieve",
        77 => "Granos de nieve",
        80..=82 => "Chubascos",
        85 | 86 => "Chubascos de nieve",
        95 => "Tormenta",
        96 | 99 => "Tormenta con granizo",
        _ => return format!("código meteorológico {codigo}"),
    };
    text.to_string()
}

fn split_url(url: &str) -> Option<(bool, &str, u16, &str)> {
    let (https, rest) = url
        .strip_prefix("https://")
        .map(|rest| (true, rest))
        .or_else(|| url.strip_prefix("http://").map(|rest| (false, rest)))?;
    let (host, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match host.rsplit_once(':') {
        Some((name, port)) => (name, port.parse().ok()?),
        None => (host, if https { 443 } else { 80 }),
    };
    Some((https, host, port, path))
}

#[cfg(windows)]
fn http_get(url: &str) -> io::Result<String> {
    use windows::{
        Win32::Networking::WinHttp::{
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WinHttpCloseHandle,
            WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpReadData,
            WinHttpReceiveResponse, WinHttpSendRequest,
        },
        core::PCWSTR,
    };

    struct Handle(*mut std::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: handle WinHTTP abierto por nosotros en esta llamada.
                let _ = unsafe { WinHttpCloseHandle(self.0) };
            }
        }
    }
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }
    fn check<T>(result: windows::core::Result<T>, what: &str) -> io::Result<T> {
        result.map_err(|error| {
            io::Error::other(format!("{what} falló (0x{:08X})", error.code().0 as u32))
        })
    }

    let (https, host, port, path) = split_url(url)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "URL no válida"))?;
    let agent = wide("Mint/0.1.0");
    // SAFETY: strings anchas locales vivas durante cada llamada síncrona.
    let session = unsafe {
        WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    };
    if session.is_null() {
        return Err(io::Error::last_os_error());
    }
    let session = Handle(session);
    let host_wide = wide(host);
    // SAFETY: handle de sesión nuestro y aún abierto; host_wide vive en la llamada.
    let connect = unsafe { WinHttpConnect(session.0, PCWSTR(host_wide.as_ptr()), port, 0) };
    if connect.is_null() {
        return Err(io::Error::last_os_error());
    }
    let connect = Handle(connect);
    let verb = wide("GET");
    let path_wide = wide(path);
    // SAFETY: handles nuestros y strings locales vivas durante la llamada.
    let request = unsafe {
        WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path_wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            if https {
                WINHTTP_FLAG_SECURE
            } else {
                windows::Win32::Networking::WinHttp::WINHTTP_OPEN_REQUEST_FLAGS(0)
            },
        )
    };
    if request.is_null() {
        return Err(io::Error::last_os_error());
    }
    let request = Handle(request);
    // SAFETY: request recién abierta, sin headers ni cuerpo opcional.
    check(
        unsafe { WinHttpSendRequest(request.0, None, None, 0, 0, 0) },
        "enviar la petición",
    )?;
    // SAFETY: idem, recibir la respuesta puede tardar según la red.
    check(
        unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) },
        "recibir la respuesta",
    )?;
    let mut body = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        let mut read: u32 = 0;
        // SAFETY: buffer local con espacio para 4096 bytes; read lo acota.
        check(
            unsafe {
                WinHttpReadData(
                    request.0,
                    buffer.as_mut_ptr().cast(),
                    buffer.len() as u32,
                    &mut read,
                )
            },
            "leer la respuesta",
        )?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&buffer[..read as usize]);
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

#[cfg(not(windows))]
fn http_get(_url: &str) -> io::Result<String> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "clima solo disponible en Windows (WinHTTP)",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_open_meteo_current_fields() {
        let json = r#"{"current":{"temperature_2m":14.2,"relative_humidity_2m":55,"weather_code":3,"wind_speed_10m":8.1}}"#;
        let clima = parse_clima(json).unwrap();
        assert_eq!(clima.temperatura_c, 14.2);
        assert_eq!(clima.humedad_pct, 55);
        assert_eq!(clima.codigo, 3);
        assert_eq!(clima.viento_kmh, 8.1);
        assert_eq!(
            formatear(&clima),
            "14.2 °C, Nublado, humedad 55%, viento 8.1 km/h"
        );
    }

    #[test]
    fn skips_textual_units_when_looking_for_numeric_values() {
        // Open-Meteo repite temperature_2m en current_units como texto.
        let json = r#"{"current_units":{"temperature_2m":"°C"},"current":{"temperature_2m":19.3}}"#;
        assert_eq!(numero(json, "temperature_2m"), Some(19.3));
    }

    #[test]
    fn missing_fields_are_an_error() {
        assert!(parse_clima(r#"{"current":{}}"#).is_err());
    }

    #[test]
    fn coordinates_config_parses_and_validates_ranges() {
        assert_eq!(parse_coordenadas("19.43, -99.13"), Some((19.43, -99.13)));
        assert_eq!(parse_coordenadas("999,0"), None);
        assert_eq!(parse_coordenadas("nope"), None);
    }
}
