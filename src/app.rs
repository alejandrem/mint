use std::{
    error::Error,
    io,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

pub fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let command = args.next();
    match command.as_deref() {
        Some("__mint_wallpaper_runtime") => {
            let video = required_path(args.next())?;
            reject_extra_args(&mut args)?;
            crate::fondos::runtime::run(video)?
        }
        Some("wallpaper") => {
            let path = required_path(args.next())?;
            reject_extra_args(&mut args)?;
            report_last_error_once();
            crate::fondos::apply(path)?;
        }
        Some(command) if crate::fondos::FitMode::parse_command(command).is_some() => {
            let mode = crate::fondos::FitMode::parse_command(command).expect("guard checked");
            let path = args.next();
            reject_extra_args(&mut args)?;
            run_wallpaper_mode(mode, path.as_deref())?;
        }
        Some("restore-wallpaper") => {
            reject_extra_args(&mut args)?;
            report_last_error_once();
            crate::fondos::restore()?;
        }
        Some("__restore-last-wallpaper") => {
            reject_extra_args(&mut args)?;
            restore_last_wallpaper()?;
        }
        Some("bateria" | "battery") => {
            reject_extra_args(&mut args)?;
            run_bateria()?;
        }
        Some("hora") => {
            reject_extra_args(&mut args)?;
            let value = crate::miniconsultas::fecha_hora::ahora()?;
            println!(
                "{}",
                crate::miniconsultas::fecha_hora::formatear_hora(&value)
            );
        }
        Some("fecha") => {
            reject_extra_args(&mut args)?;
            let value = crate::miniconsultas::fecha_hora::ahora()?;
            println!(
                "{}",
                crate::miniconsultas::fecha_hora::formatear_fecha(&value)
            );
        }
        Some("fecha-hora" | "hora-fecha") => {
            reject_extra_args(&mut args)?;
            let value = crate::miniconsultas::fecha_hora::ahora()?;
            println!(
                "{}",
                crate::miniconsultas::fecha_hora::formatear_ambas(&value)
            );
        }
        Some("clima") => {
            reject_extra_args(&mut args)?;
            println!("{}", crate::miniconsultas::clima::consultar()?);
        }
        Some("wallpaper-status") => {
            reject_extra_args(&mut args)?;
            run_wallpaper_status();
        }
        Some("cancion-status") => {
            let path = args.next();
            reject_extra_args(&mut args)?;
            run_cancion_status(path.as_deref())?;
        }
        Some(command) if command.starts_with("wallpaper-bat-") => {
            reject_extra_args(&mut args)?;
            run_wallpaper_bat(command)?;
        }
        Some("music") => {
            let path = required_path(args.next())?;
            reject_extra_args(&mut args)?;
            run_music(path)?;
        }
        Some("mint" | "--mint" | "-m" | "help" | "--help" | "-h") | None => {
            reject_extra_args(&mut args)?;
            print_help();
        }
        Some(other) => {
            print_help();
            if looks_like_media_path(other) {
                return Err(format!(
                    "comando desconocido: {other}. Para reproducir usa 'music {other}' y para fondo 'wallpaper {other}'"
                )
                .into());
            }
            return Err(format!("comando desconocido: {other}").into());
        }
    }
    Ok(())
}

fn looks_like_media_path(value: &str) -> bool {
    if value.contains('\\') || value.contains('/') {
        return true;
    }
    let ext = crate::formatos::extension_of(std::path::Path::new(value));
    crate::formatos::is_audio_extension(&ext)
        || [
            "png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "webp", "mp4", "m4v", "mov", "webm",
            "avi", "wmv",
        ]
        .contains(&ext.as_str())
}

fn run_bateria() -> Result<(), Box<dyn Error>> {
    let status = crate::miniconsultas::bateria::read()?;
    println!("{}", crate::miniconsultas::bateria::format_status(&status));
    Ok(())
}

fn report_last_error_once() {
    if let Some(message) = crate::fondos::runtime::read_last_error() {
        println!("El fondo anterior terminó por un error: {message}");
        crate::fondos::runtime::clear_last_error();
    }
}

fn run_wallpaper_mode(
    mode: crate::fondos::FitMode,
    path: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    crate::fondos::save_mode(mode)?;
    println!("Modo de fondo: {}", mode.name());
    if let Some(path) = path {
        report_last_error_once();
        crate::fondos::apply(path)?;
    }
    Ok(())
}

fn run_wallpaper_status() {
    match crate::fondos::runtime::load_video_wallpaper() {
        Some(path) => println!("wallpaper-persistencia: {}", path.display()),
        None => println!("wallpaper-persistencia: ninguna"),
    }
    match crate::fondos::runtime::autostart_status() {
        Some(command) => println!("autostart: registrado ({command})"),
        None => println!("autostart: no registrado"),
    }
    println!("modo: {}", crate::fondos::load_mode().name());
    match crate::fondos::runtime::read_paused_state() {
        Some((true, reason)) => println!("estado: pausado ({reason})"),
        Some((false, _)) => println!("estado: reproduciendo"),
        None => println!("estado: desconocido"),
    }
    match crate::fondos::runtime::read_last_error() {
        Some(message) => println!("ultimo-error: {message}"),
        None => println!("ultimo-error: ninguno"),
    }
}

fn parse_wallpaper_bat(command: &str) -> Option<u8> {
    let value = command
        .strip_prefix("wallpaper-bat-")?
        .parse::<u16>()
        .ok()
        .filter(|value| *value <= 100)?;
    Some(value as u8)
}

fn run_wallpaper_bat(command: &str) -> Result<(), Box<dyn Error>> {
    let threshold = parse_wallpaper_bat(command).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "uso: wallpaper-bat-<0..100> (0 desactiva la pausa por batería)",
        )
    })?;
    crate::miniconsultas::bateria::save_threshold(threshold)?;
    if threshold == 0 {
        println!("Pausa por batería desactivada");
    } else {
        println!("El fondo en video se pausará al llegar a {threshold}% de batería (sin CA)");
    }
    Ok(())
}

fn restore_last_wallpaper() -> Result<(), Box<dyn Error>> {
    let Some(path) = crate::fondos::runtime::load_video_wallpaper() else {
        return Ok(());
    };
    if !path.is_file() {
        crate::fondos::runtime::clear_video_wallpaper();
        return Ok(());
    }
    crate::fondos::apply(path)?;
    Ok(())
}

fn required_path(value: Option<String>) -> Result<String, io::Error> {
    value.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "falta indicar una ruta"))
}

fn reject_extra_args(args: &mut impl Iterator<Item = String>) -> Result<(), io::Error> {
    if args.next().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "se recibieron argumentos sobrantes; consulta 'mint --help'",
        ));
    }
    Ok(())
}

fn run_cancion_status(path: Option<&str>) -> Result<(), Box<dyn Error>> {
    let mut counter = String::new();
    let target = match path {
        Some(value) => PathBuf::from(value),
        None => match crate::musica::Player::read_now_playing_state() {
            Some(state) => {
                if let Some(total) = state.duration_secs {
                    counter = format!(
                        " | {}",
                        formato_contador(
                            Duration::from_secs(state.position_secs),
                            Duration::from_secs(total)
                        )
                    );
                }
                state.path
            }
            None => {
                println!("cancion-actual: ninguna");
                return Ok(());
            }
        },
    };
    if !target.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("archivo no encontrado: {}", target.display()),
        )
        .into());
    }
    if crate::formatos::detect_audio(&target).is_some() {
        let name = target
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| target.display().to_string());
        println!("cancion-actual: {name} ({}){counter}", target.display());
    } else {
        let ext = crate::formatos::extension_of(&target);
        if crate::formatos::is_audio_extension(&ext) {
            println!("archivo renombrado a {ext}: intenta con otro archivo");
        } else {
            println!("archivo no compatible");
        }
    }
    Ok(())
}

fn run_music(folder: String) -> Result<(), Box<dyn Error>> {
    // Validar firmas antes de abrir el dispositivo de audio: un renombrado
    // debe fallar con su mensaje claro aunque no haya salida de sonido.
    let _validated = crate::musica::MusicLibrary::scan(&folder)?;
    let mut player = crate::musica::Player::new()?;
    let total = player.load_folder(folder)?;
    println!("Pistas encontradas: {total}");
    report_notices(&mut player);
    player.play();
    let result = control_loop(&mut player);
    crate::musica::Player::clear_now_playing();
    result?;
    Ok(())
}

fn report_notices(player: &mut crate::musica::Player) {
    for notice in player.take_notices() {
        eprintln!("Mint: {notice}");
    }
}

fn control_loop(player: &mut crate::musica::Player) -> io::Result<()> {
    println!(
        "Comandos: play, pause, siguiente, anterior, bucle on|off, aleatorio on|off, volume 0..200, quit"
    );
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for line in io::stdin().lines() {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    let mut last_path: Option<PathBuf> = None;
    let mut last_status_print: Option<Instant> = None;
    loop {
        player.advance_if_finished()?;
        player.sync_now_playing_file();
        report_notices(player);
        let current_path = player.current_track_path().map(PathBuf::from);
        if current_path != last_path {
            if current_path.is_some() {
                print_status_line(player);
                last_status_print = Some(Instant::now());
            }
            last_path = current_path;
        } else if current_path.is_some()
            && !player.is_paused()
            && last_status_print.is_some_and(|at| at.elapsed() >= Duration::from_secs(10))
        {
            print_status_line(player);
            last_status_print = Some(Instant::now());
        }
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(Ok(line)) => {
                if dispatch(player, &line)? {
                    return Ok(());
                }
                if player.current_track_path().is_some() {
                    print_status_line(player);
                    last_status_print = Some(Instant::now());
                    last_path = player.current_track_path().map(PathBuf::from);
                }
            }
            Ok(Err(error)) => return Err(error),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

fn print_status_line(player: &crate::musica::Player) {
    let Some(path) = player.current_track_path() else {
        return;
    };
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let counter = match (player.current_position(), player.current_duration()) {
        (Some(position), Some(total)) => format!(" | {}", formato_contador(position, total)),
        _ => String::new(),
    };
    println!("Ahora suena: {name}{counter}");
}

/// Contador `mm:ss/mm:ss`; si la duración llega a 100 minutos o más,
/// pasa a `hh:mm:ss/hh:mm:ss` para que los minutos nunca desborden.
fn formato_contador(position: Duration, total: Duration) -> String {
    if total.as_secs() >= 6000 {
        format!("{}/{}", formato_hms(position), formato_hms(total))
    } else {
        format!("{}/{}", formato_ms(position), formato_ms(total))
    }
}

fn formato_ms(value: Duration) -> String {
    let secs = value.as_secs();
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn formato_hms(value: Duration) -> String {
    let secs = value.as_secs();
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn dispatch(player: &mut crate::musica::Player, line: &str) -> io::Result<bool> {
    let mut parts = line.split_whitespace();
    let command = parts.next().unwrap_or("");
    let argument = parts.next();
    let has_extra = parts.next().is_some();

    match command {
        "play" if argument.is_none() => player.play(),
        "pause" if argument.is_none() => player.pause(),
        "siguiente" | "next" => {
            if argument.is_some() || has_extra {
                println!("Uso: siguiente");
                return Ok(false);
            }
            if !player.next_track()? {
                println!("no hay mas canciones que reproducir opciones: quit | bucle | anterior");
            }
        }
        "anterior" | "previous" | "prev" => {
            if argument.is_some() || has_extra {
                println!("Uso: anterior");
                return Ok(false);
            }
            player.previous()?;
        }
        "bucle" if !has_extra => match argument {
            Some("on") => player.set_loop(true),
            Some("off") => player.set_loop(false),
            None => {
                let next = !player.is_loop();
                player.set_loop(next);
                println!("bucle: {}", if next { "activado" } else { "desactivado" });
            }
            _ => println!("Uso: bucle on|off"),
        },
        "aleatorio" if !has_extra => match argument {
            Some("on") => player.set_shuffle(true)?,
            Some("off") => player.set_shuffle(false)?,
            _ => println!("Uso: aleatorio on|off"),
        },
        "volume" if !has_extra => {
            if let Err(error) = apply_volume(player, argument) {
                println!("{error}. Uso: volume 0..200");
            }
        }
        "aleatorio" => println!("Uso: aleatorio on|off"),
        "bucle" => println!("Uso: bucle on|off"),
        "volume" => println!("Uso: volume 0..200"),
        "quit" | "exit" if argument.is_none() => return Ok(true),
        "play" | "pause" | "quit" | "exit" => {
            println!("El comando '{command}' no acepta argumentos");
        }
        _ => println!("Comando desconocido"),
    }
    Ok(false)
}

fn apply_volume(player: &mut crate::musica::Player, value: Option<&str>) -> io::Result<()> {
    let volume = parse_volume(value)?;
    player.set_volume(volume).map_err(io::Error::other)
}

fn parse_volume(value: Option<&str>) -> io::Result<u16> {
    let parsed = value.and_then(|v| v.parse::<u16>().ok()).ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "volumen inválido: usa 0..200")
    })?;
    if parsed > 200 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "volumen máximo 200",
        ));
    }
    Ok(parsed)
}

fn print_help() {
    crate::miniconsultas::ayuda::imprimir();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_path_argument() {
        assert!(required_path(None).is_err());
        assert_eq!(required_path(Some("album".into())).unwrap(), "album");
    }

    #[test]
    fn volume_command_validates_the_range() {
        assert_eq!(parse_volume(Some("200")).unwrap(), 200);
        assert!(parse_volume(Some("201")).is_err());
        assert!(parse_volume(Some("loud")).is_err());
    }

    #[test]
    fn counter_format_switches_to_hours_at_100_minutes() {
        assert_eq!(
            formato_contador(Duration::from_secs(0), Duration::from_secs(154)),
            "00:00/02:34"
        );
        assert_eq!(
            formato_contador(Duration::from_secs(5999), Duration::from_secs(5999)),
            "99:59/99:59"
        );
        assert_eq!(
            formato_contador(Duration::from_secs(0), Duration::from_secs(6000)),
            "00:00:00/01:40:00"
        );
        assert_eq!(
            formato_contador(Duration::from_secs(3661), Duration::from_secs(7200)),
            "01:01:01/02:00:00"
        );
    }

    #[test]
    fn wallpaper_bat_command_validates_the_range() {
        assert_eq!(parse_wallpaper_bat("wallpaper-bat-50"), Some(50));
        assert_eq!(parse_wallpaper_bat("wallpaper-bat-0"), Some(0));
        assert_eq!(parse_wallpaper_bat("wallpaper-bat-100"), Some(100));
        assert_eq!(parse_wallpaper_bat("wallpaper-bat-101"), None);
        assert_eq!(parse_wallpaper_bat("wallpaper-bat--1"), None);
        assert_eq!(parse_wallpaper_bat("wallpaper-bat-abc"), None);
        assert_eq!(parse_wallpaper_bat("wallpaper-bat-"), None);
        assert_eq!(parse_wallpaper_bat("wallpaper-bat"), None);
        assert_eq!(parse_wallpaper_bat("bateria"), None);
    }
}
