use super::{MusicLibrary, Track};
use rand::seq::SliceRandom;
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink};
use std::fs::File;
use std::io;
use std::path::Path;

pub struct Player {
    _stream: OutputStream,
    sink: Sink,
    tracks: Vec<Track>,
    volume: f32,
    shuffled: bool,
}

impl Player {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let stream = OutputStreamBuilder::open_default_stream()?;
        let sink = Sink::connect_new(stream.mixer());
        Ok(Self {
            _stream: stream,
            sink,
            tracks: Vec::new(),
            volume: 1.0,
            shuffled: false,
        })
    }

    pub fn load_folder(&mut self, folder: impl AsRef<Path>) -> io::Result<usize> {
        self.tracks = MusicLibrary::scan(folder)?.into_tracks();
        self.queue_tracks()?;
        Ok(self.tracks.len())
    }

    fn queue_tracks(&self) -> io::Result<()> {
        self.sink.clear();
        let tracks = ordered_tracks(&self.tracks, self.shuffled);
        for track in tracks {
            let file = File::open(track.0)?;
            let decoder = Decoder::try_from(file).map_err(io::Error::other)?;
            self.sink.append(decoder);
        }
        self.sink.set_volume(self.volume);
        Ok(())
    }

    pub fn play(&self) {
        set_paused(&self.sink, false);
    }
    pub fn pause(&self) {
        set_paused(&self.sink, true);
    }

    pub fn set_shuffle(&mut self, enabled: bool) -> io::Result<()> {
        self.shuffled = enabled;
        self.queue_tracks()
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
        self.tracks.len()
    }
}

fn volume_gain(percent: u16) -> Result<f32, &'static str> {
    if percent > 200 {
        return Err("el volumen debe estar entre 0 y 200");
    }
    Ok(f32::from(percent) / 100.0)
}

fn ordered_tracks(tracks: &[Track], shuffled: bool) -> Vec<Track> {
    let mut ordered = tracks.to_vec();
    if shuffled {
        ordered.shuffle(&mut rand::thread_rng());
    }
    ordered
}

fn set_paused(sink: &Sink, paused: bool) {
    if paused {
        sink.pause();
    } else {
        sink.play();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_converts_percent_to_gain() {
        assert_eq!(volume_gain(0), Ok(0.0));
        assert_eq!(volume_gain(100), Ok(1.0));
        assert_eq!(volume_gain(200), Ok(2.0));
    }

    #[test]
    fn volume_rejects_values_over_limit() {
        assert!(volume_gain(201).is_err());
    }

    #[test]
    fn shuffle_can_be_enabled_and_disabled() {
        let tracks = vec![Track("a.mp3".into()), Track("b.mp3".into())];
        assert_eq!(ordered_tracks(&tracks, false), tracks);
        assert_eq!(ordered_tracks(&tracks, true).len(), 2);
    }

    #[test]
    fn playback_state_can_be_paused_and_resumed() {
        let (sink, _queue) = Sink::new();
        set_paused(&sink, true);
        assert!(sink.is_paused());
        set_paused(&sink, false);
        assert!(!sink.is_paused());
    }
}
