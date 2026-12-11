# Comportamiento esperado (no bugs)

Cosas que parecen bugs a primera vista, pero son decisiones de diseño
documentadas en el código o el README. Si algo de aquí se va a cambiar,
es una decisión de producto nueva, no una corrección.

## 1. `restore-wallpaper` no restaura la imagen estática anterior

Issue #12, cerrada como comportamiento esperado.

`restore-wallpaper` significa **detener el video en vivo**, no «volver
al fondo que había antes». Así quedó definido desde el diseño:

- Si el fondo activo es un **video** de Mint, al restaurar se detiene el
  runtime y vuelve a verse el fondo estático de Windows que estaba
  debajo del video.
- Si antes aplicaste una **imagen estática** con Mint, esa imagen *es*
  ahora el fondo estático de Windows: reemplazarlo es justo lo que hace
  aplicar un fondo. Mint nunca guardó una copia del anterior, así que no
  hay nada que «restaurar» a la imagen previa.

Guardar respaldo del wallpaper anterior (con `SPI_GETDESKWALLPAPER`)
sería una funcionalidad nueva, no la corrección de una falla; por eso
la #12 se cerró como `not planned` y la limitación sigue documentada en
el README ("Límite de restauración de fondos estáticos").

Nota: la persistencia tras reinicio del *video* sí existe (autostart);
`restore-wallpaper` también la borra para que el video no resucite.

## 2. Pausar y luego cambiar de pista reproduce la siguiente de inmediato

Parece un bug («debería quedarse en pausa y yo le doy play»), pero es
el comportamiento definido en `musica/player.rs`: al cambiar de pista
(`siguiente`, `anterior`, o avance automático) la música **siempre se
reanuda**, aunque estuviera en pausa.

La idea es de flujo continuo: cambiar de pista es una acción afirmativa
de escuchar lo siguiente, y quedarse en silencio sobre una canción que
nunca arrancó sería más raro. Si quieres quedarte en pausa sobre la
pista nueva, el orden es: cambiar de pista primero, pausar después.
