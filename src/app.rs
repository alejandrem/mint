use std::{error::Error, io, sync::mpsc, time::Duration};

pub fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("__mint_wallpaper_runtime") {
        return crate::fondos::runtime::run(args.next().ok_or("falta la ruta del video")?)
            .map_err(Into::into);
    }
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("wallpaper") => crate::fondos::apply(required_path(args.next())?)?,
        Some("restore-wallpaper") => crate::fondos::restore()?,
        Some("music") => run_music(required_path(args.next())?)?,
        _ => print_help(),
    }
    Ok(())
}

fn required_path(value: Option<String>) -> Result<String, io::Error> {
    value.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "falta indicar una ruta"))
}

fn run_music(folder: String) -> Result<(), Box<dyn Error>> {
    let mut player = crate::musica::Player::new()?;
    let total = player.load_folder(folder)?;
    println!("Pistas encontradas: {total}");
    player.play();
    control_loop(&mut player)?;
    Ok(())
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
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(Ok(line)) if dispatch(player, &line)? => return Ok(()),
            Ok(Err(error)) => return Err(error),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
            _ => {}
        }
    }
}

fn dispatch(player: &mut crate::musica::Player, line: &str) -> io::Result<bool> {
    let mut parts = line.split_whitespace();
    match parts.next().unwrap_or("") {
        "play" => player.play(),
        "pause" => player.pause(),
        "siguiente" | "next" => {
            player.next_track()?;
        }
        "anterior" | "previous" | "prev" => {
            player.previous()?;
        }
        "aleatorio" => player.set_shuffle(parts.next() == Some("on"))?,
        "volume" => apply_volume(player, parts.next())?,
        "quit" | "exit" => return Ok(true),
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
