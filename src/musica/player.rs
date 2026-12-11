use super::{MusicLibrary, Playlist, Track};
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink};
use std::{fs::File, io, path::Path};

pub struct Player {
    _stream: OutputStream,
    sink: Sink,
    playlist: Playlist,
    volume: f32,
}

impl Player {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let mut stream = OutputStreamBuilder::open_default_stream()?;
        stream.log_on_drop(false);
        let sink = Sink::connect_new(stream.mixer());
        Ok(Self {
            _stream: stream,
            sink,
            playlist: Playlist::default(),
            volume: 1.0,
        })
    }

    pub fn load_folder(&mut self, folder: impl AsRef<Path>) -> io::Result<usize> {
        self.playlist = Playlist::new(MusicLibrary::scan(folder)?.into_tracks());
        self.sink.clear();
        self.load_current()?;
        Ok(self.playlist.track_count())
    }

    fn load_current(&self) -> io::Result<()> {
        if let Some(track) = self.playlist.current() {
            self.append_track(track)?;
            self.sink.set_volume(self.volume);
            self.sink.play();
        }
        Ok(())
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
        self.sink.clear();
        self.load_current()?;
        Ok(true)
    }

    pub fn previous(&mut self) -> io::Result<bool> {
        if self.playlist.previous().is_none() {
            return Ok(false);
        }
        self.sink.clear();
        self.load_current()?;
        Ok(true)
    }

    pub fn advance_if_finished(&mut self) -> io::Result<()> {
        if self.sink.empty() && self.playlist.advance_after_finish().is_some() {
            self.sink.clear();
            self.load_current()?;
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
