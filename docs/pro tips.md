# Pro tips para trabajar en Mint

## Audio: probar decodificación sin hardware

- Construye el reproductor de prueba con `Sink::new()` y conserva el `SourcesQueueOutput` que devuelve. No abras `OutputStream` en pruebas unitarias: eso requiere un dispositivo de audio disponible.
- Consume muestras de la cola en la prueba. Crear `Decoder` y encolarlo no obliga por sí solo a decodificar los frames MP3; leer muestras verifica que el decoder realmente produce PCM.
- Nombra la fixture inválida para que ordene antes que la válida (`00-invalid.mp3`, `01-tone.mp3`). El scanner ordena las rutas y así el test siempre recorre primero la ruta de omisión.
- Mantén `Player::new()` como constructor de producción; el constructor interno con `Sink` inyectado es el punto de aislamiento para pruebas.

## Video: smoke test en Windows

- `tests/windows_video_smoke.rs` es un target de integración independiente y está ignorado en la corrida normal. Ejecuta únicamente en una sesión Windows interactiva con el escritorio visible.
- Lanza el binario real con `CARGO_BIN_EXE_mint` en este smoke test. `current_exe()` desde un test de integración apunta al harness de pruebas; el runtime copia ese ejecutable y saldría sin iniciar `mint::app::run()`.
- El test ejecuta `restore-wallpaper` aun si falla el comando `wallpaper`. Conserva esa limpieza al modificar el test.
- La prueba cambia el wallpaper real. No hay una API en Mint que recupere un wallpaper dinámico de terceros que estuviera activo antes; documenta este límite junto a cualquier instrucción manual.
- Mantén las pruebas rápidas con `FakeDesktop`. El smoke test confirma integración con Media Foundation y Windows; no sustituye pruebas deterministas del enrutamiento.

## Fixtures y CI

- Las fixtures de audio/video están bajo `tests/fixtures/` y son datos de prueba pequeños bajo CC0. Incluye fuente, licencia, formato y SHA-256 en `tests/fixtures/README.md`.
- Versiona esas fixtures: la prueba MP3 de CI las necesita y el smoke test de Windows usa el MP4. No las agregues a `.gitignore`.
- `cargo test --locked --all-targets` compila el smoke de Windows, pero no lo ejecuta por estar ignorado. El hardware físico y la presentación final del escritorio se comprueban manualmente.
