//! Fecha y hora locales de Windows (`GetLocalTime`), solo consulta.
//! Formato ISO legible por humanos y por el agente: `2026-12-13` y
//! `02:45:31` en hora local de 24h.

use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FechaHora {
    pub anio: u16,
    pub mes: u8,
    pub dia: u8,
    pub hora: u8,
    pub minuto: u8,
    pub segundo: u8,
}

pub fn ahora() -> io::Result<FechaHora> {
    #[cfg(windows)]
    {
        // SAFETY: GetLocalTime solo lee el reloj del sistema y devuelve
        // la estructura por valor; sin punteros del llamante.
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        Ok(FechaHora {
            anio: now.wYear,
            mes: now.wMonth as u8,
            dia: now.wDay as u8,
            hora: now.wHour as u8,
            minuto: now.wMinute as u8,
            segundo: now.wSecond as u8,
        })
    }
    #[cfg(not(windows))]
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "fecha y hora disponibles solo en Windows",
    ))
}

pub fn formatear_fecha(value: &FechaHora) -> String {
    format!("{:04}-{:02}-{:02}", value.anio, value.mes, value.dia)
}

pub fn formatear_hora(value: &FechaHora) -> String {
    format!("{:02}:{:02}:{:02}", value.hora, value.minuto, value.segundo)
}

pub fn formatear_ambas(value: &FechaHora) -> String {
    format!("{} {}", formatear_fecha(value), formatear_hora(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn muestra() -> FechaHora {
        FechaHora {
            anio: 2026,
            mes: 12,
            dia: 13,
            hora: 2,
            minuto: 5,
            segundo: 9,
        }
    }

    #[test]
    fn formats_zero_padded_iso() {
        let value = muestra();
        assert_eq!(formatear_fecha(&value), "2026-12-13");
        assert_eq!(formatear_hora(&value), "02:05:09");
        assert_eq!(formatear_ambas(&value), "2026-12-13 02:05:09");
    }
}
