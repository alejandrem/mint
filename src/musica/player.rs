use super::{MusicLibrary, Playlist, Track};
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink};
use std::{
    fs::File,
    io,
    path::{Path, PathBuf},
};

pub struct Player {
    _stream: Option<OutputStream>,
    sink: Sink,
    playlist: Playlist,
    volume: f32,
    notices: Vec<String>,
    persist_now_playing: bool,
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
        }
    }

    pub fn now_playing_file() -> PathBuf {
        crate::miniconsultas::bateria::mint_config_dir().join("cancion-actual.txt")
    }

    pub fn read_now_playing() -> Option<PathBuf> {
        let text = std::fs::read_to_string(Self::now_playing_file()).ok()?;
        let trimmed = text.trim();
        (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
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
        self.load_playable()
    }

    /// Carga la pista actual; si no se puede abrir o decodificar, la omite,
    /// guarda un aviso y prueba con la siguiente. Devuelve `false` si se
    /// acabaron las pistas sin encontrar una reproducible.
    fn load_playable(&mut self) -> bool {
        while let Some(track) = self.playlist.current().cloned() {
            match self.append_track(&track) {
                Ok(()) => {
                    self.sink.set_volume(self.volume);
                    self.sink.play();
                    if self.persist_now_playing {
                        let _ = std::fs::create_dir_all(
                            Self::now_playing_file()
                                .parent()
                                .map(Path::to_path_buf)
                                .unwrap_or_default(),
                        );
                        let _ =
                            std::fs::write(Self::now_playing_file(), track.0.display().to_string());
                    }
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

    fn append_track(&self, track: &Track) -> io::Result<()> {
        let decoder = Decoder::try_from(File::open(&track.0)?).map_err(io::Error::other)?;
        self.sink.append(decoder);
        Ok(())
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
        if self.sink.empty() && self.playlist.advance_after_finish().is_some() {
            self.reload_current();
        }
        Ok(())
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
