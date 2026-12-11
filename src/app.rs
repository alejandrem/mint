use std::{error::Error, io, sync::mpsc, time::Duration};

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
            crate::fondos::apply(path)?;
        }
        Some("restore-wallpaper") => {
            reject_extra_args(&mut args)?;
            crate::fondos::restore()?;
        }
        Some("music") => {
            let path = required_path(args.next())?;
            reject_extra_args(&mut args)?;
            run_music(path)?;
        }
        Some("help" | "--help" | "-h") | None => {
            reject_extra_args(&mut args)?;
            print_help();
        }
        Some(other) => {
            print_help();
            return Err(format!("comando desconocido: {other}").into());
        }
    }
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

fn run_music(folder: String) -> Result<(), Box<dyn Error>> {
    let mut player = crate::musica::Player::new()?;
    let total = player.load_folder(folder)?;
    println!("Pistas encontradas: {total}");
    report_notices(&mut player);
    player.play();
    control_loop(&mut player)?;
    Ok(())
}

fn report_notices(player: &mut crate::musica::Player) {
    for notice in player.take_notices() {
        eprintln!("Mint: {notice}");
    }
}

fn control_loop(player: &mut crate::musica::Player) -> io::Result<()> {
    println!("Comandos: play, pause, siguiente, anterior, aleatorio on|off, volume 0..200, quit");
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for line in io::stdin().lines() {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    loop {
        player.advance_if_finished()?;
        report_notices(player);
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(Ok(line)) => {
                if dispatch(player, &line)? {
                    return Ok(());
                }
            }
            Ok(Err(error)) => return Err(error),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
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
            player.next_track()?;
        }
        "anterior" | "previous" | "prev" => {
            if argument.is_some() || has_extra {
                println!("Uso: anterior");
                return Ok(false);
            }
            player.previous()?;
        }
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
    println!(
        "Mint\n  mint music <carpeta-o-archivo>\n  mint wallpaper <imagen-o-video>\n  mint restore-wallpaper"
    );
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
}
