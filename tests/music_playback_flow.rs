use mint::musica::{MusicLibrary, Playlist, Track};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

fn music_fixture(names: &[&str]) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "mint-e2e-{}-{}",
        std::process::id(),
        NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&folder).unwrap();
    for name in names {
        let bytes: &[u8] = if name.ends_with(".mp3") {
            b"ID3\x04\x00\x00\x00\x00\x00\x00"
        } else if name.ends_with(".wav") {
            b"RIFF\x24\x00\x00\x00WAVE"
        } else if name.ends_with(".ogg") {
            b"OggS\x00\x02"
        } else if name.ends_with(".flac") {
            b"fLaC\x00\x00\x00\x22"
        } else if name.ends_with(".aiff") {
            b"FORM\x00\x00\x00\x00AIFF"
        } else {
            b"fixture"
        };
        fs::write(folder.join(name), bytes).unwrap();
    }
    folder
}

#[test]
fn complete_track_navigation_and_random_mode_flow() {
    let folder = music_fixture(&[
        "05.mp3",
        "01.wav",
        "04.ogg",
        "02.flac",
        "03.aiff",
        "notes.txt",
    ]);
    let library = MusicLibrary::scan(&folder).unwrap();
    let mut player = Playlist::new(library.into_tracks());
    let ordered: Vec<_> = ["01.wav", "02.flac", "03.aiff", "04.ogg", "05.mp3"]
        .iter()
        .map(|n| Track(folder.join(n)))
        .collect();
    assert_eq!(player.current(), Some(&ordered[0]));
    assert_eq!(player.previous(), Some(&ordered[0]));
    assert_eq!(player.next_track(), Some(&ordered[1]));
    assert_eq!(player.advance_after_finish(), Some(&ordered[2]));
    let history = player.order()[..3].to_vec();
    player.set_random(true);
    assert!(player.is_random());
    assert_eq!(&player.order()[..3], &history);
    let random_order = player.order().to_vec();
    player.set_random(true);
    assert_eq!(player.order(), random_order);
    let fourth = player.advance_after_finish().unwrap().clone();
    assert!(ordered[3..].contains(&fourth));
    let fifth = player.next_track().unwrap().clone();
    assert_ne!(fourth, fifth);
    assert!(player.next_track().is_none());
    assert!(player.advance_after_finish().is_none());
    assert_eq!(player.previous(), Some(&fourth));
    player.set_random(false);
    assert!(!player.is_random());
    assert_eq!(player.current(), Some(&fourth));
    assert_eq!(player.next_track(), Some(&fifth));
    assert!(player.next_track().is_none());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn empty_and_single_track_flow_has_safe_navigation_edges() {
    let empty_dir = music_fixture(&["readme.txt"]);
    let mut empty = Playlist::new(MusicLibrary::scan(&empty_dir).unwrap().into_tracks());
    assert!(empty.next_track().is_none());
    assert!(empty.previous().is_none());
    empty.set_random(true);
    assert!(empty.current().is_none());
    fs::remove_dir_all(empty_dir).unwrap();

    let one_dir = music_fixture(&["only.ogg"]);
    let one = MusicLibrary::scan(&one_dir).unwrap().into_tracks();
    let mut single = Playlist::new(one.clone());
    assert_eq!(single.current(), one.first());
    assert!(single.next_track().is_none());
    assert_eq!(single.previous(), one.first());
    single.set_random(true);
    assert_eq!(single.current(), one.first());
    fs::remove_dir_all(one_dir).unwrap();
}
