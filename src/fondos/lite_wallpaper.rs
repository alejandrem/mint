use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub fn set_image(path: &Path) -> io::Result<()> {
    let mut command = Command::new(runtime_path()?);
    command.arg("--set-image").arg(path);
    launch(command)
}

pub fn set_video(path: &Path) -> io::Result<()> {
    let runtime = runtime_path()?;
    let poster = std::env::temp_dir().join(format!("mint-wallpaper-{}.png", std::process::id()));
    make_poster(&runtime, path, &poster)?;
    let mut command = Command::new(runtime);
    command
        .arg("--set-video")
        .arg(path)
        .arg("--poster")
        .arg(&poster);
    launch(command)
}

fn launch(mut command: Command) -> io::Result<()> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::sleep(std::time::Duration::from_millis(200));
    if let Some(status) = child.try_wait()? {
        if !status.success() {
            return Err(io::Error::other("Lite Wallpaper rechazó el archivo"));
        }
    }
    Ok(())
}

fn make_poster(runtime: &Path, video: &Path, poster: &Path) -> io::Result<()> {
    let metadata = poster.with_extension("json");
    let status = Command::new(runtime.with_file_name("LiteWallpaper.exe"))
        .arg("--preview")
        .arg(video)
        .arg(poster)
        .arg(&metadata)
        .status()?;
    let _ = std::fs::remove_file(metadata);
    if status.success() && poster.is_file() {
        return Ok(());
    }
    Err(io::Error::other(
        "Lite Wallpaper no pudo generar el poster del video",
    ))
}

fn runtime_path() -> io::Result<PathBuf> {
    if let Some(value) = std::env::var_os("MINT_LITE_WALLPAPER_RUNTIME") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Ok(path);
        }
    }
    runtime_candidates()
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "instala Lite Wallpaper o define MINT_LITE_WALLPAPER_RUNTIME",
            )
        })
}

fn runtime_candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join("LiteWallpaper.Runtime.exe"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        paths.push(PathBuf::from(local).join("Programs/LiteWallpaper/LiteWallpaper.Runtime.exe"));
    }
    paths
}

pub fn restore() -> io::Result<()> {
    let status = restore_runtime(&runtime_path()?)?;
    if !status.success() {
        return Err(io::Error::other(
            "Lite Wallpaper no pudo restaurar el fondo",
        ));
    }
    Ok(())
}

pub fn restore_if_available() -> io::Result<()> {
    let runtime = match runtime_path() {
        Ok(path) => path,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if !restore_runtime(&runtime)?.success() {
        return Err(io::Error::other(
            "Lite Wallpaper no pudo detener el fondo activo",
        ));
    }
    Ok(())
}

fn restore_runtime(runtime: &Path) -> io::Result<std::process::ExitStatus> {
    Command::new(runtime).arg("--restore").status()
}
