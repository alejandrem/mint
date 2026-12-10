# Mint

Reproductor de musica local y control de fondos de escritorio, escrito en Rust. La interfaz actual es de consola; `src/main.rs` enruta los comandos hacia los modulos de cada area.

## Requisitos

- Rust y Cargo (stable).
- Windows para cambiar el fondo del escritorio.
- Lite Wallpaper instalado para fondos WebP y videos. Mint detecta `LiteWallpaper.Runtime.exe` junto al programa o en `%LOCALAPPDATA%\Programs\LiteWallpaper`. Tambien puedes indicar la ruta con `MINT_LITE_WALLPAPER_RUNTIME`.

## Comandos esenciales

Desde la raiz del proyecto:

```powershell
# Reproducir una carpeta, incluidas sus subcarpetas
cargo run -- music "C:\Users\aleja\OneDrive\Music"

# Reproducir un archivo individual
cargo run -- music "C:\Users\aleja\OneDrive\Music\cancion.mp3"

# Cambiar el fondo
cargo run -- wallpaper "C:\Users\aleja\Pictures\fondo.png"
cargo run -- wallpaper "C:\Users\aleja\Videos\fondo.mp4"

# Restaurar el fondo desde Lite Wallpaper
cargo run -- restore-wallpaper

# Ejecutar verificaciones
cargo test
cargo fmt --all -- --check
```

Mientras corre el reproductor, escribe un comando y presiona Enter:

| Comando | Accion |
| --- | --- |
| `play` / `pause` | Reanudar o pausar |
| `siguiente` / `anterior` | Cambiar de pista |
| `aleatorio on` / `aleatorio off` | Mezclar pistas pendientes o devolverlas al orden por ruta |
| `volume 0` a `volume 200` | Ajustar el volumen |
| `quit` | Cerrar el reproductor |

El reproductor reconoce MP3, WAV, OGG, FLAC, AIFF, AIF y M4A. Escanea carpetas de forma recursiva y tambien acepta un archivo individual.

Los fondos estaticos PNG, JPG/JPEG, BMP, GIF y TIFF se aplican con la API de Windows. WebP y videos (`.mp4`, `.m4v`, `.mov`, `.mkv`, `.webm`, `.avi`, `.wmv`) usan Lite Wallpaper.

### Limite de restauracion de fondos estaticos

Las imagenes aplicadas directamente con la API de Windows no se guardan en la configuracion de Lite Wallpaper. Por eso `restore-wallpaper` puede detener/restaurar un fondo vivo administrado por Lite Wallpaper, pero no deshace una imagen estatica ni recupera la imagen previa o el fondo original de Windows. Aplica otra imagen para cambiar ese fondo.

## Estructura

```text
src/
|-- main.rs                    # Entrada general del programa
|-- app.rs                     # Comandos de consola y coordinacion
|-- lib.rs                     # Modulos publicos
|-- musica/
|   |-- mod.rs                 # API de musica
|   |-- scanner.rs             # Busqueda y filtros de archivos de audio
|   |-- player.rs              # Salida, volumen, play/pause y controles
|   |-- player_tests.rs        # Pruebas unitarias del reproductor
|   |-- playlist.rs            # Orden, historial, anterior/siguiente y aleatorio
|   `-- playlist_tests.rs      # Pruebas unitarias de la lista
`-- fondos/
    |-- mod.rs                 # API de fondos
    |-- windows.rs             # Seleccion y aplicacion en Windows
    |-- windows_tests.rs       # Pruebas unitarias de formatos
    `-- lite_wallpaper.rs      # Integracion con Lite Wallpaper

tests/
|-- music_flow.rs              # Escaneo de biblioteca
|-- music_playback_flow.rs     # Flujo de navegacion de pistas
|-- wallpaper.rs               # Integracion de pruebas de fondos
`-- wallpaper/
    |-- flow.rs                 # Formatos admitidos y ruteo
    `-- static_replacement.rs   # Transicion de video a imagen

docs/
`-- bugs resueltos.md          # Incidentes y correcciones conocidas

.github/workflows/ci.yml       # Formato y pruebas en Windows/Linux
```

## Funcionamiento

`main.rs` delega a `app.rs`. `music` escanea la ruta y crea una lista; `Player` la envia al dispositivo de audio y procesa los controles de consola. `Playlist` conserva el historial para que cambiar el modo aleatorio no reinicie la pista actual.

`wallpaper` valida la ruta y el formato, y envia el archivo al backend correspondiente. El E2E usa un destino simulado para comprobar la seleccion y el ruteo sin reemplazar el fondo del equipo durante las pruebas.

## CI

GitHub Actions ejecuta `cargo fmt --all -- --check` y `cargo test --locked --all-targets` en Windows y Ubuntu para cada push y pull request.

## LISCENCE 
APACHE 2.0
