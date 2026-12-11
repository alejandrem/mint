# Smoke test manual de wallpaper de video

La CI no puede certificar que el video se vea: corre sin un escritorio
interactivo real. Esta checklist se ejecuta a mano en una sesión Windows
interactiva, tras cambios en el runtime y en cada release.

## Checklist

1. Aplicar el video de prueba:
   `cargo run -- wallpaper .\tests\fixtures\video\sample.mp4`
   - [ ] El video se ve como fondo, debajo de los iconos, sin ventana negra.
2. Reemplazar por una imagen estática:
   `cargo run -- wallpaper <una-imagen.png>`
   - [ ] El video se detiene y la imagen queda como fondo.
3. Restaurar:
   `cargo run -- restore-wallpaper`
   - [ ] El runtime se detiene (sin procesos mint residuales) y queda el
     fondo estático anterior.
4. Persistencia (si el autostart quedó registrado):
   reiniciar la sesión o la PC y esperar unos segundos.
   - [ ] El video vuelve solo como fondo tras el login.
   - [ ] `cargo run -- wallpaper-status` muestra ruta y autostart.
5. Pausa por pantalla completa: abrir un juego o video fullscreen.
   - [ ] El fondo se pausa; al salir, se reanuda solo.
6. Pausa por batería: drenar (o simular) hasta el umbral configurado.
   - [ ] Sin CA y en/bajo el umbral, el fondo se pausa.
   - [ ] Con CA conectado, se reanuda.
7. Desktop y escritorios virtuales: clic en el fondo y cambio de
   escritorio virtual ida y vuelta.
   - [ ] El fondo no se pausa (las clases del escritorio se excluyen).

## Resultado

- 2026-12-11: persistencia tras reinicio, pausa por batería y falsos
  positivos de clic/escritorio virtual verificados manualmente por el
  desarrollador. Primer frame y errores posteriores al arranque son
  limitación conocida (issue #23).
- Tras la auditoría #20: el desarrollador aplicó
  `tests/fixtures/video/sample.mp4` y confirmó visualmente que el video
  se ve en movimiento como fondo, también tras dividir `runtime_ipc`
  en un archivo por tarea.
