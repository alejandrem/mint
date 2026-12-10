use super::*;

#[test]
fn classifies_images_and_videos_case_insensitively() {
    assert!(matches!(
        media_kind(Path::new("wall.JpEg")),
        Ok(MediaKind::Image)
    ));
    assert!(matches!(
        media_kind(Path::new("loop.MP4")),
        Ok(MediaKind::Video)
    ));
    assert!(matches!(
        media_kind(Path::new("photo.webp")),
        Ok(MediaKind::WebImage)
    ));
}

#[test]
fn rejects_unknown_media_types() {
    assert!(media_kind(Path::new("music.mp3")).is_err());
}
