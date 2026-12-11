//! Registro del lanzamiento activo del runtime: permite que un proceso
//! nuevo (otro `mint` en otra terminal) señale y limpie exactamente el
//! runtime que sigue vivo, en vez de adivinar por nombres fijos globales.

use std::{fs, io, path::PathBuf};

use super::runtime_dir;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LaunchRecord {
    pub launch_id: String,
    pub staged_exe: PathBuf,
    pub status_file: PathBuf,
    pub pid: Option<u32>,
}

fn record_path() -> PathBuf {
    runtime_dir().join("current-launch.txt")
}

pub(super) fn write_record(record: &LaunchRecord) -> io::Result<()> {
    let path = record_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = format!(
        "launch_id={}\nstaged_exe={}\nstatus_file={}\n",
        record.launch_id,
        record.staged_exe.display(),
        record.status_file.display()
    );
    if let Some(pid) = record.pid {
        text.push_str(&format!("pid={pid}\n"));
    }
    fs::write(path, text)
}

pub(super) fn load_record() -> Option<LaunchRecord> {
    parse_record(&fs::read_to_string(record_path()).ok()?)
}

pub(super) fn clear_record() {
    let _ = fs::remove_file(record_path());
}

fn parse_record(text: &str) -> Option<LaunchRecord> {
    let mut launch_id = None;
    let mut staged_exe = None;
    let mut status_file = None;
    let mut pid = None;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "launch_id" => launch_id = Some(value.trim().to_string()),
            "staged_exe" => staged_exe = Some(PathBuf::from(value.trim())),
            "status_file" => status_file = Some(PathBuf::from(value.trim())),
            "pid" => pid = value.trim().parse().ok(),
            _ => {}
        }
    }
    Some(LaunchRecord {
        launch_id: launch_id?,
        staged_exe: staged_exe?,
        status_file: status_file?,
        pid,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_text_roundtrips() {
        let record = LaunchRecord {
            launch_id: "7-123-0".to_string(),
            staged_exe: PathBuf::from(r"C:\Mint\runtime\mint-runtime-ab12.exe"),
            status_file: PathBuf::from(r"C:\Mint\runtime\7-123-0.status"),
            pid: Some(4321),
        };
        let text = format!(
            "launch_id={}\nstaged_exe={}\nstatus_file={}\npid={}\n",
            record.launch_id,
            record.staged_exe.display(),
            record.status_file.display(),
            record.pid.unwrap()
        );
        assert_eq!(parse_record(&text), Some(record));
    }

    #[test]
    fn incomplete_record_is_none() {
        assert_eq!(parse_record("launch_id=solo\n"), None);
        assert_eq!(parse_record(""), None);
    }
}
