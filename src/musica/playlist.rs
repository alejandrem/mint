use super::Track;
use rand::seq::SliceRandom;
use std::collections::HashSet;

#[derive(Clone, Debug, Default)]
pub struct Playlist {
    library: Vec<Track>,
    order: Vec<Track>,
    current: Option<usize>,
    random: bool,
    loop_mode: bool,
}

impl Playlist {
    pub fn new(mut tracks: Vec<Track>) -> Self {
        tracks.sort_by(|a, b| a.0.cmp(&b.0));
        let current = (!tracks.is_empty()).then_some(0);
        Self {
            library: tracks.clone(),
            order: tracks,
            current,
            random: false,
            loop_mode: false,
        }
    }

    pub fn current(&self) -> Option<&Track> {
        self.current.and_then(|i| self.order.get(i))
    }
    pub fn order(&self) -> &[Track] {
        &self.order
    }
    pub fn track_count(&self) -> usize {
        self.library.len()
    }
    pub fn is_random(&self) -> bool {
        self.random
    }
    pub fn is_loop(&self) -> bool {
        self.loop_mode
    }
    pub fn set_loop(&mut self, enabled: bool) {
        self.loop_mode = enabled;
    }

    pub fn next_track(&mut self) -> Option<&Track> {
        let index = next_index(self.current, self.order.len(), self.loop_mode)?;
        self.current = Some(index);
        self.current()
    }

    pub fn advance_after_finish(&mut self) -> Option<&Track> {
        self.next_track()
    }

    pub fn previous(&mut self) -> Option<&Track> {
        let index = previous_index(self.current, self.order.len(), self.loop_mode)?;
        self.current = Some(index);
        self.current()
    }

    pub fn set_random(&mut self, enabled: bool) {
        if self.random == enabled {
            return;
        }
        let history = self
            .current
            .map(|i| self.order[..=i].to_vec())
            .unwrap_or_default();
        self.order = queue_with_future(&history, &self.library, enabled);
        self.current = history.len().checked_sub(1);
        self.random = enabled;
    }
}

fn next_index(current: Option<usize>, length: usize, loop_mode: bool) -> Option<usize> {
    let current = current.filter(|_| length > 0)?;
    let next = current + 1;
    if next < length {
        Some(next)
    } else if loop_mode {
        Some(0)
    } else {
        None
    }
}

fn previous_index(current: Option<usize>, length: usize, loop_mode: bool) -> Option<usize> {
    let current = current.filter(|_| length > 0)?;
    if current > 0 {
        Some(current - 1)
    } else if loop_mode {
        Some(length - 1)
    } else {
        // Sin bucle, anterior en la primera pista se queda y la
        // reproduce desde el principio (comportamiento esperado).
        Some(0)
    }
}

fn queue_with_future(history: &[Track], tracks: &[Track], random: bool) -> Vec<Track> {
    let played: HashSet<_> = history.iter().map(|track| &track.0).collect();
    let mut future: Vec<_> = tracks
        .iter()
        .filter(|t| !played.contains(&t.0))
        .cloned()
        .collect();
    if random {
        future.shuffle(&mut rand::thread_rng());
    }
    let mut order = history.to_vec();
    order.extend(future);
    order
}

#[cfg(test)]
#[path = "playlist_tests.rs"]
mod tests;
