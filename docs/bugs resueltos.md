# Bugs resueltos

## Video activo al cambiar a una imagen estatica

### Sintoma

Al aplicar un MP4 y luego un PNG/JPG, el video podia seguir activo por debajo de la imagen estatica. Los escritorios virtuales llegaban a mostrar fondos diferentes o revelar la imagen anterior al ejecutar `restore-wallpaper`.

### Causa

Las imagenes comunes se aplican directamente con `SystemParametersInfoW`. Esa llamada no informa al runtime de video de Mint (el proceso lanzado con `__mint_wallpaper_runtime`) que debe detener el video activo; el video y la nueva imagen quedaban en capas/estados distintos.

### Correccion

Antes de aplicar cualquier fondo (imagen estatica, WebP o video), Mint detiene el video activo: `restore_live` senala el evento de parada del runtime, espera a que se detenga y borra las copias temporales del ejecutable. Despues aplica la imagen con la API de Windows. Esto tambien cubre WebP, que se convierte a BMP despues de la restauracion. Si la restauracion falla, Mint aborta el cambio de imagen para no dejarla debajo del video.

Si no hay ningun video activo, la restauracion previa no hace nada y las imagenes compatibles con la API nativa de Windows se aplican igual.

### Limite conocido

`SystemParametersInfoW` cambia el fondo estatico de Windows, pero Mint no conserva una copia del fondo anterior. Por eso `restore-wallpaper` no puede recuperar automaticamente la imagen estatica previa ni el fondo original de Windows. Solo detiene el video y deja visible el fondo estatico que estaba debajo.
