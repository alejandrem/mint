# Bugs resueltos

## Video activo al cambiar a una imagen estatica

### Sintoma

Al aplicar un MP4 y luego un PNG/JPG, el video podia seguir activo por debajo de la imagen estatica. Los escritorios virtuales llegaban a mostrar fondos diferentes o revelar la imagen anterior al ejecutar `restore-wallpaper`.

### Causa

Las imagenes comunes se aplican directamente con `SystemParametersInfoW`. Esa llamada no informa al runtime de Lite Wallpaper que debe detener el video activo; el video y la nueva imagen quedaban en capas/estados distintos.

### Correccion

Antes de aplicar una imagen estatica, Mint pide a Lite Wallpaper restaurar/detener el fondo vivo. Despues aplica la imagen con la API de Windows. Esto tambien cubre WebP antes de enviarlo a Lite Wallpaper. Si la restauracion falla, Mint aborta el cambio de imagen para no dejarla debajo del video.

Si Lite Wallpaper no esta instalado, la restauracion previa se omite y las imagenes compatibles con la API nativa de Windows siguen funcionando.

### Limite conocido

`SystemParametersInfoW` cambia el fondo estatico de Windows, pero Mint no conserva una copia del fondo anterior en Lite Wallpaper. Por eso `restore-wallpaper` no puede recuperar automaticamente la imagen estatica previa ni el fondo original de Windows. Solo restaura fondos gestionados por Lite Wallpaper.
