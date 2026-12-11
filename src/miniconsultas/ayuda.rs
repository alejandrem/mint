pub const TEXTO: &str = "\
Mint
Reproductor de música local y fondos animados para Windows.

USO:
    mint <comando> [argumentos]
    cargo run -- <comando>          (en desarrollo)

COMANDOS:
    music <carpeta-o-archivo>       Reproducir música local (recursivo)
    wallpaper <imagen-o-video>      Poner imagen o video como fondo
    restore-wallpaper               Detener el video y borrar su persistencia
    wallpaper-status                Mostrar persistencia y autostart del fondo
    cancion-status [archivo]        Mostrar la canción actual o validar un archivo
    bateria                         Mostrar nivel y estado de la batería

    wallpaper-bat-<0..100>          Pausar el fondo en video a ese % sin CA
                                    (0 desactiva la pausa por batería)
     wallpaper-status               mostrar el estado actual del fondo 
OPCIONES:
    -h, --help                      Mostrar esta ayuda
    mint                            Mostrar esta ayuda
";

pub fn imprimir() {
    print!("{TEXTO}");
}

#[cfg(test)]
mod tests {
    use super::TEXTO;

    #[test]
    fn help_lists_every_command() {
        for command in [
            "music",
            "wallpaper",
            "restore-wallpaper",
            "wallpaper-status",
            "bateria",
            "wallpaper-bat-<0..100>",
        ] {
            assert!(TEXTO.contains(command), "falta {command} en la ayuda");
        }
    }
}
