<h1 align="center">Mint</h1>

<p align="center">Reproductor de música local y fondos animados para Windows, escrito en Rust.</p>
<p align="center"><code>Interfaz de consola</code> · <code>Windows 10/11 para video</code> · <code>Licencia Apache-2.0</code></p>

## Requisitos

- Rust y Cargo (stable).
- Windows para cambiar el fondo del escritorio.
- Windows 10/11 para cambiar el fondo y reproducir video. Mint usa su propio runtime y Media Foundation incluida en Windows.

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

# Detener el video y mostrar de nuevo el fondo de Windows
cargo run -- restore-wallpaper

# Ejecutar verificaciones
cargo test --locked --all-targets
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

## Pruebas y comprobación de audio/video

La CI ejecuta `cargo test --locked --all-targets` en Windows y Linux. Una prueba unitaria carga el MP3 sintético, consume muestras decodificadas desde la cola y verifica que una pista MP3 inválida se omita con un aviso. Usa `Sink::new()` sin abrir un dispositivo de audio, así que no necesita altavoces ni hardware de sonido.

<div align="center">
  <strong>La CI comprueba decodificación y ciclo de vida; no puede certificar sonido audible ni presentación visual.</strong>
</div>

<details>
<summary><strong>Smoke test manual de audio</strong></summary>

En Windows, conecta un dispositivo de audio y ejecuta:

```powershell
cargo run -- music .\tests\fixtures\audio
```

En la consola del reproductor, prueba `pause`, `play`, `volume 50` y `quit`. El fixture es un tono sintético corto; vuelve a ejecutar el comando si termina antes de probar los controles.

</details>

<details>
<summary><strong>Smoke test manual de video en Windows</strong></summary>

Ejecuta el video y, al terminar de revisarlo, restaura el fondo:

```powershell
cargo run -- wallpaper .\tests\fixtures\video\sample.mp4
cargo run -- restore-wallpaper
```

También hay un smoke test automatizado contra el runtime y escritorio reales de Windows. Está ignorado por defecto porque modifica temporalmente el fondo y requiere una sesión interactiva:

```powershell
cargo test --test windows_video_smoke -- --ignored --exact real_video_wallpaper_starts_and_restores --nocapture
```

El test siempre intenta ejecutar `restore` después del intento de inicio. Ejecútalo solo en una sesión de prueba: Mint no recupera un fondo dinámico previo de terceros; al restaurar, queda visible el fondo estático que esté debajo.

</details>

Los fixtures sintéticos son CC0; su procedencia, formato y hashes están en [tests/fixtures/README.md](tests/fixtures/README.md).

Los fondos estaticos PNG, JPG/JPEG, BMP, GIF y TIFF se aplican con la API de Windows. **Formatos de video aceptados:** MP4, M4V, MOV, WebM, AVI y WMV. Se reproducen desde una copia del ejecutable de Mint guardada en `%LOCALAPPDATA%\Mint\runtime\`, integrada debajo de los iconos; esto permite recompilar Mint mientras un video sigue activo. El runtime se lanza oculto desde esa carpeta propia y el binario no está firmado, así que Defender/SmartScreen pueden mostrar una advertencia la primera vez. Media Foundation de Windows decodifica el contenido, así que la reproducción depende de los códecs disponibles en Windows y sus extensiones instaladas. El audio se silencia y la reproducción vuelve al inicio al terminar.

Mint activa DPI por monitor antes de crear la ventana del video para dimensionarla en pixeles fisicos y cubrir el escritorio tambien con escalado de pantalla.

WebP se decodifica dentro de Mint y se convierte a BMP para aplicar la imagen con la API de Windows. El archivo convertido se guarda en `%LOCALAPPDATA%\Mint\wallpapers`.

### Limite de restauracion de fondos estaticos

Las imagenes estaticas se aplican directamente con la API de Windows. `restore-wallpaper` detiene el video y deja visible el fondo estatico que estaba debajo; no recupera una imagen anterior reemplazada por otro fondo estatico.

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
    |-- webp.rs                # Decodificacion WebP a una imagen compatible con Windows
    `-- runtime/
        |-- mod.rs             # Lanzamiento y control del runtime de Mint
        |-- runtime_windows.rs # Media Foundation y ciclo de vida del reproductor
        |-- runtime_ipc.rs     # Señales de inicio y cierre del proceso
        |-- wallpaper_callback.rs # Eventos de reproducción y repetición
        |-- dpi_awareness.rs    # Inicialización DPI por monitor
        |-- desktop_layout.rs  # Prioridad de capas Progman/WorkerW
        |-- display.rs         # Validación de dimensiones físicas
        |-- desktop_parent.rs  # Selección de Progman/WorkerW en Windows reciente
        `-- desktop_host.rs    # Ventana integrada al escritorio de Windows

tests/
|-- cli.rs                     # Argumentos de consola como subprocess
|-- fixtures/
|   |-- README.md              # Procedencia, licencia y hashes de las muestras
|   |-- audio/tone.mp3         # Tono para probar decodificación sin hardware
|   `-- video/sample.mp4       # Clip para smoke test de Windows
|-- music_flow.rs              # Escaneo de biblioteca
|-- music_playback_flow.rs     # Flujo de navegacion de pistas
|-- wallpaper.rs               # Integracion de pruebas de fondos
|-- windows_video_smoke.rs      # Smoke test real de Windows, ignorado por defecto
`-- wallpaper/                  # Flujos de fondos y pruebas DPI
    |-- flow.rs                 # Formatos admitidos y ruteo
    |-- static_replacement.rs   # Transicion de video a imagen
    |-- desktop_flow.rs        # Video, reemplazos y restore de extremo a extremo
    `-- dpi_awareness.rs       # DPI por monitor en Windows

docs/
|-- bugs resueltos.md          # Incidentes y correcciones conocidas
`-- pro tips.md                # Consejos para pruebas y mantenimiento

.github/workflows/ci.yml       # Formato y pruebas en Windows/Linux
```

## Funcionamiento

`main.rs` delega a `app.rs`. `music` escanea la ruta y crea una lista; `Player` la envia al dispositivo de audio y procesa los controles de consola. `Playlist` conserva el historial para que cambiar el modo aleatorio no reinicie la pista actual.

`wallpaper` valida la ruta y el formato, detiene el video anterior si hace falta y usa el backend nativo de Windows. El video permanece activo hasta cambiar el fondo o ejecutar `restore-wallpaper`. Los cambios de fondo y las restauraciones se coordinan entre procesos; si ya hay una operación en curso, Mint pide reintentarlo en 10 segundos.

## CI

GitHub Actions ejecuta `cargo fmt --all -- --check` y `cargo test --locked --all-targets` en Windows y Ubuntu para cada push y pull request.

## Licencia

Apache-2.0
