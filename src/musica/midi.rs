//! Soporte MIDI (SMF) sintetizado con el GS Wavetable Synth de Windows
//! vía WinMM (`midiOut*`): no se descarga ni trae ningún `.sf2`, el
//! sintetizador y su banco de sonidos son del sistema.
//!
//! Estrategia: `MidiSource` es una fuente de rodio que no entrega PCM al
//! `Sink` (devuelve silencio a 44.1 kHz), pero va disparando los mensajes
//! MIDI cortos al sintetizador del sistema según el tiempo musical. Así
//! el reproductor la trata como cualquier otra pista: pausa, posición,
//! duración y fin de pista funcionan igual.

use std::{fs, io, path::Path, time::Duration};

#[derive(Clone, Debug, PartialEq)]
pub struct TimedMidiEvent {
    pub at: Duration,
    pub message: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedMidi {
    pub events: Vec<TimedMidiEvent>,
    pub total_duration: Duration,
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, count: usize) -> io::Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(count)
            .ok_or_else(|| invalid("desbordamiento de cursor MIDI"))?;
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| invalid("archivo MIDI truncado"))?;
        self.pos = end;
        Ok(slice)
    }
    fn byte(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> io::Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> io::Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn vlq(&mut self) -> io::Result<u32> {
        let mut value: u32 = 0;
        for _ in 0..4 {
            let byte = self.byte()?;
            value = (value << 7) | u32::from(byte & 0x7f);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(invalid("cantidad variable demasiado larga"))
    }
    fn skip(&mut self, count: usize) -> io::Result<()> {
        self.take(count)?;
        Ok(())
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}

pub fn parse_smf(bytes: &[u8]) -> io::Result<ParsedMidi> {
    let mut cursor = Cursor { bytes, pos: 0 };
    if cursor.take(4)? != b"MThd" {
        return Err(invalid("no es un archivo MIDI (falta MThd)"));
    }
    let header_len = cursor.u32()? as usize;
    if header_len < 6 {
        return Err(invalid("cabecera MIDI demasiado corta"));
    }
    let format = cursor.u16()?;
    let track_count = cursor.u16()?;
    let division = cursor.u16()?;
    if format > 1 {
        return Err(invalid("MIDI formato 2 no soportado"));
    }
    if division == 0 || division & 0x8000 != 0 {
        return Err(invalid("división MIDI no soportada (SMPTE)"));
    }
    cursor.skip(header_len - 6)?;

    let ppq = f64::from(division);
    let mut raw_events: Vec<(u64, u32)> = Vec::new();
    let mut tempos: Vec<(u64, u32)> = Vec::new();
    let mut max_tick: u64 = 0;

    for _ in 0..track_count {
        if cursor.take(4)? != b"MTrk" {
            return Err(invalid("pista MIDI sin MTrk"));
        }
        let track_len = cursor.u32()? as usize;
        let track_end = cursor
            .pos
            .checked_add(track_len)
            .ok_or_else(|| invalid("pista MIDI desbordada"))?;
        if track_end > bytes.len() {
            return Err(invalid("pista MIDI truncada"));
        }
        let mut tick: u64 = 0;
        let mut running_status: Option<u8> = None;
        while cursor.pos < track_end {
            tick += u64::from(cursor.vlq()?);
            let first = cursor.byte()?;
            let status = if first & 0x80 != 0 {
                if first < 0xf0 {
                    running_status = Some(first);
                }
                first
            } else {
                cursor.pos -= 1;
                running_status.ok_or_else(|| invalid("running status sin estado previo"))?
            };
            match status {
                0xff => {
                    let meta_type = cursor.byte()?;
                    let len = cursor.vlq()? as usize;
                    let data = cursor.take(len)?;
                    if meta_type == 0x51 && len == 3 {
                        tempos.push((tick, u32::from_be_bytes([0, data[0], data[1], data[2]])));
                    }
                    if meta_type == 0x2f {
                        break;
                    }
                }
                0xf0 | 0xf7 => {
                    let len = cursor.vlq()? as usize;
                    cursor.skip(len)?;
                }
                0x80..=0xbf | 0xd0..=0xef => {
                    let data1 = cursor.byte()?;
                    let data2 = cursor.byte()?;
                    raw_events.push((
                        tick,
                        u32::from(status) | u32::from(data1) << 8 | u32::from(data2) << 16,
                    ));
                }
                0xc0..=0xdf => {
                    let data1 = cursor.byte()?;
                    raw_events.push((tick, u32::from(status) | u32::from(data1) << 8));
                }
                _ => return Err(invalid("mensaje MIDI no soportado")),
            }
        }
        cursor.pos = track_end;
        max_tick = max_tick.max(tick);
    }

    let segments = tempo_segments(&mut tempos, ppq);
    let mut events: Vec<TimedMidiEvent> = raw_events
        .into_iter()
        .map(|(tick, message)| TimedMidiEvent {
            at: tick_to_duration(tick, &segments, ppq),
            message,
        })
        .collect();
    events.sort_by_key(|event| event.at);
    Ok(ParsedMidi {
        events,
        total_duration: tick_to_duration(max_tick, &segments, ppq),
    })
}

/// Segmentos (tick inicial, segundos acumulados al llegar, µs por negra).
fn tempo_segments(tempos: &mut [(u64, u32)], ppq: f64) -> Vec<(u64, f64, f64)> {
    tempos.sort_by_key(|(tick, _)| *tick);
    let mut segments = vec![(0u64, 0.0f64, 500_000.0f64)];
    for &(tick, micros) in tempos.iter() {
        if micros == 0 {
            continue;
        }
        let seconds = tick_to_duration(tick, &segments, ppq).as_secs_f64();
        match segments.iter_mut().find(|(start, _, _)| *start == tick) {
            Some(segment) => segment.2 = f64::from(micros),
            None => segments.push((tick, seconds, f64::from(micros))),
        }
    }
    segments
}

fn tick_to_duration(tick: u64, segments: &[(u64, f64, f64)], ppq: f64) -> Duration {
    let mut current = segments[0];
    for segment in segments {
        if segment.0 <= tick {
            current = *segment;
        } else {
            break;
        }
    }
    let (start_tick, start_seconds, micros_per_quarter) = current;
    let seconds =
        start_seconds + (tick - start_tick) as f64 * micros_per_quarter / 1_000_000.0 / ppq;
    Duration::from_secs_f64(seconds.max(0.0))
}

pub struct MidiSource {
    events: Vec<TimedMidiEvent>,
    next_event: usize,
    samples_emitted: u64,
    total_duration: Duration,
    #[cfg(windows)]
    device: MidiOutDevice,
}

impl MidiSource {
    pub fn open(path: &Path) -> io::Result<Self> {
        let parsed = parse_smf(&fs::read(path)?)?;
        #[cfg(windows)]
        {
            Ok(Self {
                events: parsed.events,
                next_event: 0,
                samples_emitted: 0,
                total_duration: parsed.total_duration,
                device: MidiOutDevice::open()?,
            })
        }
        #[cfg(not(windows))]
        {
            let _ = parsed;
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "MIDI solo disponible en Windows (sintetizador GS del sistema)",
            ))
        }
    }

    fn current_time(&self) -> Duration {
        Duration::from_secs_f64(self.samples_emitted as f64 / (44_100.0 * 2.0))
    }
}

impl Iterator for MidiSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        #[cfg(windows)]
        while self.next_event < self.events.len()
            && self.events[self.next_event].at <= self.current_time()
        {
            let message = self.events[self.next_event].message;
            // SAFETY: el handle es nuestro y sigue abierto en el campo
            // device de esta misma estructura durante toda la reproducción.
            let _ = unsafe {
                windows::Win32::Media::Audio::midiOutShortMsg(self.device.handle(), message)
            };
            self.next_event += 1;
        }
        #[cfg(not(windows))]
        while self.next_event < self.events.len()
            && self.events[self.next_event].at <= self.current_time()
        {
            self.next_event += 1;
        }
        let total_samples = (self.total_duration.as_secs_f64() * 44_100.0 * 2.0) as u64;
        if self.samples_emitted >= total_samples && self.next_event >= self.events.len() {
            return None;
        }
        self.samples_emitted += 1;
        Some(0.0)
    }
}

impl rodio::Source for MidiSource {
    fn current_span_len(&self) -> Option<usize> {
        let total = (self.total_duration.as_secs_f64() * 44_100.0 * 2.0) as u64;
        Some(total.saturating_sub(self.samples_emitted) as usize)
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        44_100
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(self.total_duration)
    }
}

#[cfg(windows)]
struct MidiOutDevice(windows::Win32::Media::Audio::HMIDIOUT);

#[cfg(windows)]
impl MidiOutDevice {
    fn open() -> io::Result<Self> {
        use windows::Win32::Media::Audio::{HMIDIOUT, MIDI_WAVE_OPEN_TYPE, midiOutOpen};

        let mut handle = HMIDIOUT::default();
        // SAFETY: handle válido para escribir; el mapper (-1) es el
        // sintetizador GS de Windows. Sin callback: mensajes cortos síncronos.
        let result = unsafe { midiOutOpen(&mut handle, u32::MAX, 0, 0, MIDI_WAVE_OPEN_TYPE(0)) };
        if result != 0 {
            return Err(io::Error::other(format!(
                "sin sintetizador MIDI de Windows disponible (código {result})"
            )));
        }
        Ok(Self(handle))
    }

    fn handle(&self) -> windows::Win32::Media::Audio::HMIDIOUT {
        self.0
    }
}

#[cfg(windows)]
impl Drop for MidiOutDevice {
    fn drop(&mut self) {
        // SAFETY: este dispositivo lo abrió esta estructura y es su único
        // dueño; se reinicia (corta notas colgantes) y se cierra una vez.
        unsafe {
            let _ = windows::Win32::Media::Audio::midiOutReset(self.0);
            let _ = windows::Win32::Media::Audio::midiOutClose(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vlq(value: u32) -> Vec<u8> {
        if value < 0x80 {
            return vec![value as u8];
        }
        let mut parts = Vec::new();
        let mut rest = value;
        loop {
            parts.push((rest & 0x7f) as u8);
            rest >>= 7;
            if rest == 0 {
                break;
            }
        }
        parts.reverse();
        let head_len = parts.len() - 1;
        for part in &mut parts[..head_len] {
            *part |= 0x80;
        }
        parts
    }

    fn smf(track_data: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"MThd");
        bytes.extend_from_slice(&6u32.to_be_bytes());
        bytes.extend_from_slice(&0u16.to_be_bytes());
        bytes.extend_from_slice(&1u16.to_be_bytes());
        bytes.extend_from_slice(&480u16.to_be_bytes());
        bytes.extend_from_slice(b"MTrk");
        bytes.extend_from_slice(&(track_data.len() as u32).to_be_bytes());
        bytes.extend_from_slice(track_data);
        bytes
    }

    #[test]
    fn parses_notes_with_default_tempo() {
        let mut track = Vec::new();
        track.extend(vlq(0));
        track.extend([0x90, 60, 100]);
        track.extend(vlq(480));
        track.extend([0x80, 60, 0]);
        track.extend(vlq(0));
        track.extend([0xff, 0x2f, 0x00]);

        let parsed = parse_smf(&smf(&track)).unwrap();
        assert_eq!(parsed.events.len(), 2);
        assert_eq!(parsed.events[0].at, Duration::from_secs(0));
        assert_eq!(parsed.events[0].message, 0x90 | 60 << 8 | 100 << 16);
        assert_eq!(parsed.events[1].at, Duration::from_millis(500));
        assert_eq!(parsed.total_duration, Duration::from_millis(500));
    }

    #[test]
    fn tempo_change_shortens_later_times() {
        let mut track = Vec::new();
        track.extend(vlq(0));
        track.extend([0xff, 0x51, 0x03, 0x07, 0xa1, 0x20]); // 500_000 µs/qn por defecto
        track.extend(vlq(480));
        track.extend([0xff, 0x51, 0x03, 0x03, 0xd0, 0x90]); // 250_000 µs/qn desde el tick 480
        track.extend(vlq(480));
        track.extend([0x90, 60, 100]);
        track.extend(vlq(0));
        track.extend([0xff, 0x2f, 0x00]);

        let parsed = parse_smf(&smf(&track)).unwrap();
        assert_eq!(parsed.events.len(), 1);
        assert_eq!(parsed.events[0].at, Duration::from_millis(750));
    }

    #[test]
    fn rejects_text_and_truncated_data() {
        assert!(parse_smf(b"esto no es midi").is_err());
        assert!(parse_smf(b"MThd\x00\x00").is_err());
    }
}
