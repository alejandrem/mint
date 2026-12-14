<h1 align="center">Mint</h1>

<p align="center">Reproductor de música local (incluido MIDI), fondos animados y consultas del sistema para Windows, escrito en Rust.</p>
<p align="center"><code>Interfaz de consola</code> · <code>Windows 10/11 para video</code> · <code>Licencia Apache-2.0</code></p>

Mint es también el escritorio de trabajo de un agente: música de fondo,
wallpaper en movimiento que sobrevive reinicios, y consultas rápidas
(hora, fecha, batería, clima) desde la misma terminal.

## Requisitos

- Rust y Cargo (stable).
- Windows para cambiar el fondo del escritorio y usar las consultas del sistema.
- Windows 10/11 para el video de fondo. Mint usa su propio runtime y
  Media Foundation incluida en Windows.
- Para `clima`: conexión a internet (Open-Meteo no pide API key).
  El MIDI se sintetiza con el GS Wavetable Synth que ya trae Windows;
  no se descarga ningún `.sf2`.

## Descarga sin Rust (Windows)

La release [v0.1.0](https://github.com/alejandrem/mint/releases/tag/v0.1.0)
trae `mint.exe` listo para usar y `SHA256SUMS.txt` con su hash: descargalos
en una carpeta cualquiera, verificá el hash y corré `.\mint.exe --help`.

El binario **no está firmado**: SmartScreen/Defender pueden mostrar una
advertencia la primera vez. El runtime del video se copia a sí mismo en
`%LOCALAPPDATA%\Mint\runtime\` para sostener el autostart; nada más.

## Comandos esenciales

Desde la raíz del proyecto (en una PC ya compilada, el mismo comando sin
`cargo run --`: `.\mint.exe <comando>`):

```powershell
# Reproducir una carpeta (recursivo) o un archivo individual
cargo run -- music "%USERPROFILE%\Music"
cargo run -- music "%USERPROFILE%\Music\cancion.mp3"

# Cambiar el fondo (imagen o video)
cargo run -- wallpaper "%USERPROFILE%\Pictures\fondo.png"
cargo run -- wallpaper "%USERPROFILE%\Videos\fondo.mp4"

# Detener el video y volver al fondo estático (también borra la persistencia)
cargo run -- restore-wallpaper

# Estado del fondo: persistencia, autostart, modo, pausa y último error
cargo run -- wallpaper-status

# Consultas rápidas (solo lectura, sin ventanas)
cargo run -- hora
cargo run -- fecha
cargo run -- fecha-hora
cargo run -- bateria
cargo run -- clima

# Ejecutar verificaciones
cargo test --locked --all-targets
cargo fmt --all -- --check
```

### Reproductor de música

El reproductor reconoce MP3, WAV, OGG, FLAC, AIFF, AIF y M4A por
**firma de contenido** (no solo por extensión), y **MIDI** (`.mid`/`.midi`,
cabecera `MThd`) sintetizado con el GS de Windows vía WinMM. Un archivo
renombrado no se reproduce: en carpeta se salta en silencio al escanear,
y como archivo único falla con «archivo renombrado a mp3: intenta con
otro archivo».

Mientras corre, escribe un comando y presiona Enter:

| Comando | Acción |
| --- | --- |
| `play` / `pause` | Reanudar o pausar (cambiar de pista siempre reanuda: ver `docs/No bugs.md`) |
| `siguiente` / `anterior` | Cambiar de pista (en los bordes, ver abajo) |
| `bucle on` / `bucle off` | Repetir la lista al terminar: envuelve al inicio/final |
| `aleatorio on` / `aleatorio off` | Mezclar las pistas pendientes o volver al orden por ruta |
| `volume 0` a `volume 200` | Ajustar el volumen |
| `quit` | Cerrar el reproductor |

Sin bucle, `anterior` en la primera pista la reinicia desde el
principio, y `siguiente` en la última avisa: «no hay mas canciones que
reproducir opciones: quit | bucle | anterior». Con bucle activo,
`anterior` en la primera salta a la última y `siguiente` en la última
vuelve a la primera.

La terminal muestra la canción actual con contador
(`Ahora suena: tema.mp3 | 00:00/02:54`; en formato `hh:mm:ss` si el
audio dura 100 minutos o más), **sin barra de progreso**. La misma
información se consulta desde otra terminal:

```powershell
cargo run -- cancion-status            # canción actual según el reproductor
cargo run -- cancion-status ".\tema.mp3"  # valida un archivo puntual
```

### Fondo en video: modos, persistencia y pausa

```powershell
cargo run -- wallpaper-fill   "%USERPROFILE%\Videos\fondo.mp4"
cargo run -- wallpaper-fit    "%USERPROFILE%\Videos\fondo.mp4"
cargo run -- wallpaper-stretch "%USERPROFILE%\Videos\fondo.mp4"
cargo run -- wallpaper-center "%USERPROFILE%\Videos\fondo.mp4"
cargo run -- wallpaper-fill                  # sin ruta: guarda el modo por defecto
```

| Modo | Qué hace |
| --- | --- |
| `fill` (default) | Llena la pantalla recortando el exceso, sin deformar |
| `fit` | Video entero visible, escalado sin deformar (franjas laterales) |
| `stretch` | Llena la pantalla deformando el aspecto |
| `center` | Tamaño original 1:1, centrado (recorta lo que sobre) |

El modo elegido se guarda en `%LOCALAPPDATA%\Mint\wallpaper-mode.txt`
y aplica a futuros `wallpaper` y al arranque automático. **El video
persiste tras reiniciar** (autostart en `HKCU\...\Run`); `restore-wallpaper`
borra esa persistencia además de detener el video.

El fondo se **pausa solo** cuando una ventana maximizada o a pantalla
completa está al frente, y baja la batería al umbral configurado. El
umbral se ajusta con `wallpaper-bat-<0..100>` (persiste entre
reinicios; `wallpaper-bat-0` lo desactiva; default 20). Si Media
Foundation falla a mitad de reproducción, el runtime sale limpio (se
ve tu fondo estático, nunca una ventana negra viva) y el motivo queda
en `%LOCALAPPDATA%\Mint\runtime\last-error.txt`: el próximo
`wallpaper`/`restore-wallpaper` lo muestra una vez y `wallpaper-status`
lo reporta como `ultimo-error:`.

> Limitación conocida (#28): en `fit`/`center`, las franjas fuera del
> rectángulo del video muestran tu fondo estático en vez de barras
> negras opacas. Es el comportamiento actual documentado, no un crash.
> El soporte multi-monitor está abierto a contribuidores con dos
> pantallas (issue #29); hoy el video cubre un solo monitor.

### Limite de restauración de fondos estáticos

Las imágenes estáticas se aplican directamente con la API de Windows.
`restore-wallpaper` detiene el video y deja visible el fondo estático
que estaba debajo; no recupera una imagen anterior reemplazada por otro
fondo estático (no se guarda respaldo). Ver `docs/No bugs.md`.

## Consultas de clima

`clima` usa Open-Meteo (sin key) vía WinHTTP.

- Ubicación: por defecto se geolocaliza por IP; si querés una fija, crea
  `%LOCALAPPDATA%\Mint\clima-ubicacion.txt` con una línea `lat,lon`
  (ej. `-34.60,-58.38`).
- Sin red y con caché previa, responde con el último clima marcado
  `(cache)`; sin red y sin caché, falla con mensaje claro y exit 1.
- Los demás comandos de consulta son locales y no requieren red.

## Pruebas y comprobación de audio/video

La CI ejecuta `cargo test --locked --all-targets` en Windows y Linux,
más un job que exige la checklist de smoke firmada (abajo). Las pruebas
unitarias cargan el MP3 sintético y verifican decodificación sin abrir
dispositivo de audio; la CI tampoco puede certificar sonido audible ni
presentación visual: eso se verifica a mano (ver
`docs/smoke-wallpaper.md`, con su checklist de 7 puntos ya firmada).

```powershell
# Audio manual: tono sintético corto (volver a ejecutar si termina rápido)
cargo run -- music .\tests\fixtures\audio

# Video manual: aplicar sample y restaurar al terminar
cargo run -- wallpaper .\tests\fixtures\video\sample.mp4
cargo run -- restore-wallpaper
```

También hay smoke tests automatizados contra el escritorio real,
ignorados por defecto porque cambian el fondo y requieren una sesión
interactiva:

```powershell
cargo test --test windows_video_smoke -- --ignored --exact real_video_wallpaper_starts_and_restores --nocapture
cargo test --test runtime_ipc_e2e -- --ignored --exact identidad_unica_staged_estable_y_limpieza_tras_kill --nocapture
cargo test --test formatos_e2e -- --ignored --exact mp4_valido_si_se_coloca_como_fondo --nocapture
```

Los fixtures sintéticos son CC0; su procedencia, formato y hashes están en
[tests/fixtures/README.md](tests/fixtures/README.md).

## Formatos

- **Audio:** MP3, WAV, OGG, FLAC, AIFF, AIF, M4A y MIDI (`.mid`/`.midi`),
  detectados por firma de contenido. La carpeta se escanea recursivamente
  y un archivo renombrado simplemente se ignora.
- **Imagen de fondo:** PNG, JPG/JPEG, BMP, GIF, TIFF/TIF y WebP (éste se
  convierte a BMP en `%LOCALAPPDATA%\Mint\wallpapers`).
- **Video de fondo:** MP4, M4V, MOV, WebM, AVI y WMV (MKV se retiró).
  La reproducción depende de los códecs de Windows y sus extensiones
  instaladas. El audio del video se silencia y reproduce en bucle.

## Estructura

```text
src/
|-- main.rs                    # Entrada general del programa
|-- app.rs                     # Comandos de consola y coordinación
|-- lib.rs                     # Módulos públicos
|-- formatos/
|   `-- mod.rs                 # Detección por firma (audio/imagen/video)
|-- miniconsultas/
|   |-- mod.rs
|   |-- ayuda.rs               # Texto de --help (único lugar)
|   |-- bateria.rs             # Lectura de batería + umbral de pausa
|   |-- fecha_hora.rs          # GetLocalTime con formato ISO
|   `-- clima.rs               # Open-Meteo vía WinHTTP, caché y ubicación
|-- musica/
|   |-- mod.rs                 # API de música
|   |-- scanner.rs             # Escaneo recursivo por firma
|   |-- player.rs              # Salida, volumen, estado, bucle/aleatorio
|   |-- playlist.rs            # Orden, historial y bordes con/sin bucle
|   |-- midi.rs                # Parser SMF + synth GS de Windows (WinMM)
|   |-- player_tests.rs        # Pruebas unitarias del reproductor
|   `-- playlist_tests.rs      # Pruebas unitarias de la lista
`-- fondos/
    |-- mod.rs                 # API de fondos
    |-- modo.rs                # Modos Stretch/Fill/Fit/Center + geometría
    |-- windows.rs             # Selección y aplicación en Windows
    |-- windows_tests.rs       # Pruebas unitarias de formatos
    |-- webp.rs                # Decodificación WebP a BMP para Windows
    `-- runtime/
        |-- mod.rs             # Lanzamiento y control del runtime
        |-- runtime_windows.rs # Reproductor MF, pausas, salida limpia
        |-- runtime_ipc/       # IPC por tarea, identidad única por corrida
        |   |-- mod.rs         #   Fachada, ids, last-error, estado de pausa
        |   |-- start.rs       #   Lanzar runtime (staged estable) y confirmar
        |   |-- stop.rs        #   Detener, esperar y limpiar staged propios
        |   |-- operation_guard.rs # Mutex global de operaciones de fondo
        |   |-- signals.rs     #   Eventos de stop/ready del proceso runtime
        |   `-- record.rs      #   Registro del lanzamiento activo
        |-- wallpaper_callback.rs # Eventos MF traducidos y fin de pista
        |-- persistence.rs     # Persistencia tras reinicio + autostart Run
        |-- dpi_awareness.rs   # Inicialización DPI por monitor
        |-- desktop_parent.rs  # Capas Progman/WorkerW del escritorio
        |-- desktop_layout.rs  # Prioridad de capas del escritorio
        |-- desktop_host.rs    # Ventanas host e hija del video
        `-- display.rs         # Validación de dimensiones físicas

tests/
|-- cli.rs                     # Argumentos de consola como subprocess
|-- bateria_persistencia.rs    # E2E batería/umbral/persistencia (aislado)
|-- formatos_e2e.rs            # Renombrados rechazados, válidos aceptados
|-- runtime_ipc_e2e.rs         # Identidad única, kill y limpieza reales
|-- miniconsultas_e2e.rs       # hora/fecha/batería/ayuda por subprocess
|-- fixtures/                  # Muestras CC0 (audio y video)
|-- music_flow.rs              # Escaneo de biblioteca
|-- music_playback_flow.rs     # Navegación, aleatorio y bordes
|-- wallpaper.rs               # Integración de pruebas de fondos
|-- wallpaper/                 # Flujos de fondos y pruebas DPI
|-- windows_video_smoke.rs     # Smoke real de Windows, ignorado por defecto
`-- unsafe_confinamiento.rs    # Auditoría de superficie unsafe (CI)

docs/
|-- bugs resueltos.md          # Incidentes y correcciones conocidas
|-- smoke-wallpaper.md         # Checklist manual firmada (la exige CI)
|-- No bugs.md                 # Comportamientos esperados que parecen bugs
`-- pro tips.md                # Consejos para pruebas y mantenimiento

.github/workflows/ci.yml       # fmt + tests (Win/Linux) + checklist smoke
```

## Funcionamiento

`main.rs` delega a `app.rs`. Los comandos de consulta viven en
`miniconsultas/` y solo leen el sistema (salvo `clima`, que lee la red);
el reproductor y el wallpaper comparten la detección por firma de
`formatos/`, que valida cada archivo **antes** de tocar el fondo vivo.

`music` escanea por firma (un renombrado se ignora; como archivo único
falla con mensaje claro), decodifica con rodio —y sintetiza MIDI con el
GS de Windows— y avanza por fin real de fuente, no por cola vacía.
`Playlist` conserva el historial para que el aleatorio no reinicie la
pista actual, y el bucle solo decide qué pasa en los bordes.

`wallpaper` aplica el modo configurado (default `fill`, persistido),
detiene el video anterior si hace falta y usa el backend nativo. El
runtime es un proceso detached con identidad única por lanzamiento
(eventos y estado propios en `%LOCALAPPDATA%\Mint\runtime\`), copia
staged estable por contenido, y se coordina entre procesos con el
mutex global de operaciones: si ya hay una operación en curso, Mint
pide reintentar en 10 segundos.

## CI

GitHub Actions ejecuta `cargo fmt --all -- --check` y
`cargo test --locked --all-targets` en Windows y Ubuntu, más el job
`smoke-checklist`, que exige que `docs/smoke-wallpaper.md` tenga los
puntos verificados firmados. La CI no certifica sonido audible ni
presentación visual: eso queda en el smoke manual documentado.

## Convención de idiomas

Los nombres de código y la API interna van en inglés. Los textos visibles
en consola —comandos, mensajes de error y líneas de estado— van en español
y se mantienen por compatibilidad. Una misma capa no mezcla idiomas: el
core expone datos y errores, y la capa de consola decide cómo mostrarlos.

## Licencia

Apache-2.0