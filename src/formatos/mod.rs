//! Detección de formatos por firma (magic bytes), compartida por música
//! y fondos. La firma manda sobre la extensión: un archivo válido con
//! otra extensión se reconoce igual, y un texto renombrado a `.mp4`/`.mp3`
//! se detecta como lo que es (nada válido) en vez de fingir el formato.

use std::{fs, io::Read, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioFormat {
    Mp3,
    Wav,
    Ogg,
    Flac,
    Aiff,
    M4a,
    Midi,
}

pub const AUDIO_EXTENSIONS: [&str; 9] = [
    "mp3", "wav", "ogg", "flac", "aiff", "aif", "m4a", "mid", "midi",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaSignature {
    Image,
    WebImage,
    Video,
}

pub fn extension_of(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default()
}

pub fn is_audio_extension(ext: &str) -> bool {
    AUDIO_EXTENSIONS.contains(&ext)
}

fn read_head(path: &Path, max: usize) -> Option<Vec<u8>> {
    let mut file = fs::File::open(path).ok()?;
    let mut buffer = vec![0u8; max];
    let read = file.read(&mut buffer).ok()?;
    buffer.truncate(read);
    Some(buffer)
}

pub fn detect_audio(path: &Path) -> Option<AudioFormat> {
    detect_audio_head(&read_head(path, 16)?)
}

pub fn detect_media(path: &Path) -> Option<MediaSignature> {
    detect_media_head(&read_head(path, 64)?)
}

pub fn detect_audio_head(head: &[u8]) -> Option<AudioFormat> {
    if head.starts_with(b"MThd") {
        return Some(AudioFormat::Midi);
    }
    if head.starts_with(b"ID3") || is_mp3_frame_sync(head) {
        return Some(AudioFormat::Mp3);
    }
    if head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WAVE" {
        return Some(AudioFormat::Wav);
    }
    if head.starts_with(b"OggS") {
        return Some(AudioFormat::Ogg);
    }
    if head.starts_with(b"fLaC") {
        return Some(AudioFormat::Flac);
    }
    if head.len() >= 12
        && &head[0..4] == b"FORM"
        && (&head[8..12] == b"AIFF" || &head[8..12] == b"AIFC")
    {
        return Some(AudioFormat::Aiff);
    }
    if is_ftyp(head) && is_m4a_brand(brand(head)) {
        return Some(AudioFormat::M4a);
    }
    None
}

pub fn detect_media_head(head: &[u8]) -> Option<MediaSignature> {
    if head.starts_with(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])
        || head.starts_with(&[0xff, 0xd8, 0xff])
        || head.starts_with(b"GIF87a")
        || head.starts_with(b"GIF89a")
        || head.starts_with(b"BM")
        || head.starts_with(&[0x49, 0x49, 0x2a, 0x00])
        || head.starts_with(&[0x4d, 0x4d, 0x00, 0x2a])
    {
        return Some(MediaSignature::Image);
    }
    if head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        return Some(MediaSignature::WebImage);
    }
    if head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"AVI " {
        return Some(MediaSignature::Video);
    }
    if is_ftyp(head) && !is_m4a_brand(brand(head)) {
        return Some(MediaSignature::Video);
    }
    if head.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) && contains(head, b"webm") {
        return Some(MediaSignature::Video);
    }
    if head.starts_with(&ASF_HEADER_GUID) {
        return Some(MediaSignature::Video);
    }
    None
}

const ASF_HEADER_GUID: [u8; 16] = [
    0x30, 0x26, 0xb2, 0x75, 0x8e, 0x66, 0xcf, 0x11, 0xa6, 0xd9, 0x00, 0xaa, 0x00, 0x62, 0xce, 0x6c,
];

fn is_mp3_frame_sync(head: &[u8]) -> bool {
    head.len() >= 2 && head[0] == 0xff && head[1] & 0xe0 == 0xe0
}

fn is_ftyp(head: &[u8]) -> bool {
    head.len() >= 8 && &head[4..8] == b"ftyp"
}

fn brand(head: &[u8]) -> &[u8] {
    if head.len() >= 12 { &head[8..12] } else { &[] }
}

fn is_m4a_brand(brand: &[u8]) -> bool {
    brand.starts_with(b"M4A") || brand.starts_with(b"M4B") || brand.starts_with(b"M4P")
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_valid_mp4_and_webm_signatures() {
        let mp4 = b"\x00\x00\x00\x18ftypisom\x00\x00\x00\x00";
        assert_eq!(detect_media_head(mp4), Some(MediaSignature::Video));
        let mov = b"\x00\x00\x00\x14ftypqt  \x00\x00\x00\x00";
        assert_eq!(detect_media_head(mov), Some(MediaSignature::Video));
        let mut webm = vec![0x1a, 0x45, 0xdf, 0xa3];
        webm.extend_from_slice(b"....webm");
        assert_eq!(detect_media_head(&webm), Some(MediaSignature::Video));
    }

    #[test]
    fn text_renamed_to_mp4_has_no_video_signature() {
        assert_eq!(detect_media_head(b"esto no es un video"), None);
        assert_eq!(detect_audio_head(b"esto no es una cancion"), None);
    }

    #[test]
    fn detects_audio_signatures() {
        assert_eq!(
            detect_audio_head(b"ID3\x04\x00\x00\x00"),
            Some(AudioFormat::Mp3)
        );
        assert_eq!(
            detect_audio_head(&[0xff, 0xfb, 0x90, 0x00]),
            Some(AudioFormat::Mp3)
        );
        assert_eq!(
            detect_audio_head(b"RIFF\x24\x00\x00\x00WAVE"),
            Some(AudioFormat::Wav)
        );
        assert_eq!(detect_audio_head(b"OggS\x00\x02"), Some(AudioFormat::Ogg));
        assert_eq!(
            detect_audio_head(b"fLaC\x00\x00\x00\x22"),
            Some(AudioFormat::Flac)
        );
        assert_eq!(
            detect_audio_head(b"FORM\x00\x00\x00\x00AIFF"),
            Some(AudioFormat::Aiff)
        );
        assert_eq!(
            detect_audio_head(b"\x00\x00\x00\x18ftypM4A \x00\x00\x00\x00"),
            Some(AudioFormat::M4a)
        );
        assert_eq!(
            detect_audio_head(b"MThd\x00\x00\x00\x06\x00\x00"),
            Some(AudioFormat::Midi)
        );
    }

    #[test]
    fn matroska_ebml_without_webm_doctype_is_not_webm() {
        let mut mkv = vec![0x1a, 0x45, 0xdf, 0xa3];
        mkv.extend_from_slice(b"....matroska");
        assert_eq!(detect_media_head(&mkv), None);
    }
}
