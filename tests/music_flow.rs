use mint::musica::MusicLibrary;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn folder_selection_to_music_library_flow() {
    let folder = std::env::temp_dir().join(format!(
        "mint-flow-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(folder.join("album")).unwrap();
    fs::write(folder.join("album/track.flac"), b"fLaC\x00\x00\x00\x22").unwrap();
    fs::write(folder.join("readme.md"), b"ignored").unwrap();
    let library = MusicLibrary::scan(&folder).unwrap();
    assert_eq!(library.tracks().len(), 1);
    assert!(library.tracks()[0].0.ends_with("track.flac"));
    fs::remove_dir_all(folder).unwrap();
}
