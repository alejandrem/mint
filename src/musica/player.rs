use super::{MusicLibrary, Playlist, Track};
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink, Source};
use std::{
    fs::File,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

pub struct Player {
    _stream: Option<OutputStream>,
    sink: Sink,
    playlist: Playlist,
    volume: f32,
    notices: Vec<String>,
    persist_now_playing: bool,
    source_state: Option<Arc<SourceState>>,
    last_persist: Option<Instant>,
    end_notice_emitted: bool,
}

/// Foto persistida de lo que suena, para `cancion-status` desde otro
/// proceso: ruta, posición y duración en segundos enteros.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NowPlayingState {
    pub path: PathBuf,
    pub position_secs: u64,
    pub duration_secs: Option<u64>,
}

#[derive(Debug)]
struct SourceState {
    finished: AtomicBool,
    samples: AtomicU64,
    channels: u16,
    sample_rate: u32,
    total_duration: Option<Duration>,
}

/// Envuelve el decoder contando muestras y marcando el fin real de la
/// fuente, para no depender de `Sink::empty()` a ciegas (#11).
struct TrackedSource<S> {
    inner: S,
    state: Arc<SourceState>,
}

impl<S> Iterator for TrackedSource<S>
where
    S: Iterator<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        match self.inner.next() {
            Some(sample) => {
                self.state.samples.fetch_add(1, Ordering::Relaxed);
                Some(sample)
            }
            None => {
                self.state.finished.store(true, Ordering::Relaxed);
                None
            }
        }
    }
}

impl<S> Source for TrackedSource<S>
where
    S: Source,
{
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn channels(&self) -> u16 {
        self.inner.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.state.total_duration
    }
}

impl Player {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let mut stream = OutputStreamBuilder::open_default_stream()?;
        stream.log_on_drop(false);
        let sink = Sink::connect_new(stream.mixer());
        let mut player = Self::with_sink(sink, Some(stream));
        player.persist_now_playing = true;
        Ok(player)
    }

    fn with_sink(sink: Sink, stream: Option<OutputStream>) -> Self {
        Self {
            _stream: stream,
            sink,
            playlist: Playlist::default(),
            volume: 1.0,
            notices: Vec::new(),
            persist_now_playing: false,
            source_state: None,
            last_persist: None,
            end_notice_emitted: false,
        }
    }

    pub fn now_playing_file() -> PathBuf {
        crate::miniconsultas::bateria::mint_config_dir().join("cancion-actual.txt")
    }

    pub fn read_now_playing() -> Option<PathBuf> {
        Self::read_now_playing_state().map(|state| state.path)
    }

    pub fn read_now_playing_state() -> Option<NowPlayingState> {
        let text = std::fs::read_to_string(Self::now_playing_file()).ok()?;
        parse_now_playing(&text)
    }

    fn write_now_playing(&mut self) {
        if !self.persist_now_playing {
            return;
        }
        let Some(track) = self.playlist.current() else {
            return;
        };
        if let Some(parent) = Self::now_playing_file().parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let duration = self
            .current_duration()
            .map(|value| value.as_secs().to_string())
            .unwrap_or_default();
        let text = format!(
            "path={}\nposition_secs={}\nduration_secs={duration}\n",
            track.0.display(),
            self.current_position()
                .map(|value| value.as_secs())
                .unwrap_or(0)
        );
        let _ = std::fs::write(Self::now_playing_file(), text);
        self.last_persist = Some(Instant::now());
    }

    /// Refresca el archivo de estado a lo sumo una vez por segundo; lo
    /// llama el loop de control para que `cancion-status` vea el contador.
    pub fn sync_now_playing_file(&mut self) {
        if !self.persist_now_playing {
            return;
        }
        let due = self
            .last_persist
            .is_none_or(|last| last.elapsed() >= Duration::from_secs(1));
        if due {
            self.write_now_playing();
        }
    }

    pub fn clear_now_playing() {
        let _ = std::fs::remove_file(Self::now_playing_file());
    }

    pub fn load_folder(&mut self, folder: impl AsRef<Path>) -> io::Result<usize> {
        let library = MusicLibrary::scan(folder)?;
        self.notices.extend(library.warnings().iter().cloned());
        self.playlist = Playlist::new(library.into_tracks());
        self.reload_current();
        Ok(self.playlist.track_count())
    }

    /// Devuelve y vacia los avisos acumulados (pistas omitidas, carpetas
    /// ilegibles) para que quien use el reproductor decida como mostrarlos.
    pub fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }

    /// Vacia la cola y carga la pista actual; al cambiar de pista la musica
    /// siempre se reanuda, incluso si estaba en pausa.
    fn reload_current(&mut self) -> bool {
        self.sink.clear();
        self.source_state = None;
        self.end_notice_emitted = false;
        self.load_playable()
    }

    /// Carga la pista actual; si no se puede abrir o decodificar, la omite,
    /// guarda un aviso y prueba con la siguiente. Devuelve `false` si se
    /// acabaron las pistas sin encontrar una reproducible.
    fn load_playable(&mut self) -> bool {
        let mut attempts = 0usize;
        while let Some(track) = self.playlist.current().cloned() {
            attempts += 1;
            if attempts > self.playlist.track_count() {
                // Con bucle activo, next_track envuelve: sin este tope, una
                // lista de puras inválidas giraría para siempre.
                return false;
            }
            match self.append_track(&track) {
                Ok(()) => {
                    self.sink.set_volume(self.volume);
                    self.sink.play();
                    self.write_now_playing();
                    return true;
                }
                Err(error) => {
                    let path = track.0.display();
                    self.notices.push(format!("se omitio {path}: {error}"));
                    if self.playlist.next_track().is_none() {
                        return false;
                    }
                }
            }
        }
        false
    }

    fn append_track(&mut self, track: &Track) -> io::Result<()> {
        if crate::formatos::detect_audio(&track.0) == Some(crate::formatos::AudioFormat::Midi) {
            let source = super::midi::MidiSource::open(&track.0)?;
            self.append_tracked(source);
            return Ok(());
        }
        let decoder = Decoder::try_from(File::open(&track.0)?).map_err(io::Error::other)?;
        self.append_tracked(decoder);
        Ok(())
    }

    fn append_tracked<S>(&mut self, source: S)
    where
        S: Source + Send + 'static,
    {
        let state = Arc::new(SourceState {
            finished: AtomicBool::new(false),
            samples: AtomicU64::new(0),
            channels: source.channels(),
            sample_rate: source.sample_rate(),
            total_duration: source.total_duration(),
        });
        self.source_state = Some(Arc::clone(&state));
        self.sink.append(TrackedSource {
            inner: source,
            state,
        });
    }

    pub fn play(&self) {
        set_paused(&self.sink, false);
    }
    pub fn pause(&self) {
        set_paused(&self.sink, true);
    }

    pub fn set_shuffle(&mut self, enabled: bool) -> io::Result<()> {
        self.playlist.set_random(enabled);
        Ok(())
    }

    pub fn set_loop(&mut self, enabled: bool) {
        self.playlist.set_loop(enabled);
    }

    pub fn is_loop(&self) -> bool {
        self.playlist.is_loop()
    }

    pub fn current_track_path(&self) -> Option<&Path> {
        self.playlist.current().map(|track| track.0.as_path())
    }

    pub fn current_duration(&self) -> Option<Duration> {
        self.source_state
            .as_ref()
            .and_then(|state| state.total_duration)
    }

    pub fn current_position(&self) -> Option<Duration> {
        let state = self.source_state.as_ref()?;
        if state.sample_rate == 0 {
            return None;
        }
        let frames = state.samples.load(Ordering::Relaxed) / u64::from(state.channels.max(1));
        Some(Duration::from_secs_f64(
            frames as f64 / f64::from(state.sample_rate),
        ))
    }

    pub fn next_track(&mut self) -> io::Result<bool> {
        if self.playlist.next_track().is_none() {
            return Ok(false);
        }
        Ok(self.reload_current())
    }

    pub fn previous(&mut self) -> io::Result<bool> {
        if self.playlist.previous().is_none() {
            return Ok(false);
        }
        Ok(self.reload_current())
    }

    pub fn advance_if_finished(&mut self) -> io::Result<()> {
        let Some(state) = self.source_state.clone() else {
            return Ok(());
        };
        if state.finished.load(Ordering::Relaxed) {
            // Fin real de la fuente: avanzar (o envolver con bucle).
            self.source_state = None;
            if self.playlist.advance_after_finish().is_some() {
                self.reload_current();
            } else {
                self.notify_end_of_list();
            }
            return Ok(());
        }
        if self.sink.empty() {
            // Cola vacía sin que la fuente se acabara: la salida de audio
            // falló o se detuvo a media pista. Avisar y saltar, en vez de
            // interpretar `empty()` como fin natural en silencio.
            let current = self.playlist.current().cloned();
            self.source_state = None;
            if let Some(track) = current {
                self.notices.push(format!(
                    "se detuvo la salida de audio en {}: se salta a la siguiente pista",
                    track.0.display()
                ));
            }
            if self.playlist.advance_after_finish().is_some() {
                self.reload_current();
            } else {
                self.notify_end_of_list();
            }
        }
        Ok(())
    }

    fn notify_end_of_list(&mut self) {
        if !self.end_notice_emitted {
            self.end_notice_emitted = true;
            self.notices.push(
                "no hay mas canciones que reproducir opciones: quit | bucle | anterior".to_string(),
            );
        }
    }

    pub fn set_volume(&mut self, percent: u16) -> Result<(), &'static str> {
        self.volume = volume_gain(percent)?;
        self.sink.set_volume(self.volume);
        Ok(())
    }

    pub fn volume(&self) -> u16 {
        (self.volume * 100.0) as u16
    }
    pub fn is_paused(&self) -> bool {
        self.sink.is_paused()
    }
    pub fn track_count(&self) -> usize {
        self.playlist.track_count()
    }
}

fn parse_now_playing(text: &str) -> Option<NowPlayingState> {
    // Formato actual con claves; el formato viejo era solo la ruta en una línea.
    if !text.contains('=') {
        let trimmed = text.trim();
        return (!trimmed.is_empty()).then(|| NowPlayingState {
            path: PathBuf::from(trimmed),
            position_secs: 0,
            duration_secs: None,
        });
    }
    let mut path = None;
    let mut position_secs = 0u64;
    let mut duration_secs = None;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "path" => path = Some(PathBuf::from(value.trim())),
            "position_secs" => position_secs = value.trim().parse().unwrap_or(0),
            "duration_secs" => duration_secs = value.trim().parse().ok(),
            _ => {}
        }
    }
    Some(NowPlayingState {
        path: path?,
        position_secs,
        duration_secs,
    })
}

fn volume_gain(percent: u16) -> Result<f32, &'static str> {
    if percent > 200 {
        return Err("el volumen debe estar entre 0 y 200");
    }
    Ok(f32::from(percent) / 100.0)
}

fn set_paused(sink: &Sink, paused: bool) {
    if paused {
        sink.pause();
    } else {
        sink.play();
    }
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
