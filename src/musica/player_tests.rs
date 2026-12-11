use super::*;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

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
fn playback_state_can_be_paused_and_resumed() {
    let (sink, _queue) = Sink::new();
    set_paused(&sink, true);
    assert!(sink.is_paused());
    set_paused(&sink, false);
    assert!(!sink.is_paused());
}

#[test]
fn loads_and_decodes_mp3_without_an_audio_output_device_and_ignores_renamed_tracks() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("audio")
        .join("tone.mp3");
    let folder = std::env::temp_dir().join(format!(
        "mint-player-decode-{}-{}",
        std::process::id(),
        NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("00-invalid.mp3"), b"not an MP3").unwrap();
    fs::copy(fixture, folder.join("01-tone.mp3")).unwrap();

    let (sink, output) = Sink::new();
    let mut player = Player::with_sink(sink, None);
    // El renombrado se ignora en el escaneo por firma: ni cuenta ni suena.
    assert_eq!(player.load_folder(&folder).unwrap(), 1);
    assert!(player.take_notices().is_empty());
    assert!(
        player
            .playlist
            .current()
            .is_some_and(|track| track.0.ends_with("01-tone.mp3"))
    );
    assert!(
        player.current_duration().is_some_and(|d| !d.is_zero()),
        "la duración total debe conocerse al cargar"
    );
    let consumed: Vec<f32> = output.take(8192).collect();
    assert!(
        consumed.iter().any(|sample| *sample != 0.0),
        "the queued MP3 should produce decoded, non-silent samples"
    );
    assert!(
        player.current_position().is_some_and(|p| !p.is_zero()),
        "la posición debe avanzar al consumir muestras de la fuente"
    );

    fs::remove_dir_all(folder).unwrap();
}
