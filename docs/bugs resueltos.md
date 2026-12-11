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

## Operaciones de wallpaper concurrentes

### Sintoma

Una restauracion o un cambio a imagen que coincidiera con el arranque de un video podia enviar la señal global de parada al runtime que apenas estaba iniciando. Los nombres fijos de los eventos de Windows también permitían que dos procesos compitieran por el mismo protocolo.

### Causa

El mutex original cubria el arranque de video, pero `restore-wallpaper` y los cambios a fondos estaticos no lo adquirian. Esas rutas podían señalar `STOP_EVENT` mientras el otro proceso esperaba la confirmación de inicio.

### Correccion

Todas las operaciones públicas de wallpaper (`apply` para imagen, WebP o video, y `restore`) adquieren el mismo mutex antes de enviar señales y lo mantienen durante toda la operación. Una operación concurrente se rechaza sin tocar el runtime ni aplicar un fondo, e indica que se intente de nuevo en 10 segundos.

### Verificacion

Las pruebas comprueban la exclusión del mutex entre procesos, que se pueda volver a adquirir al liberar el primero, y que una imagen o restauración rechazada no llegue a detener un video en proceso de inicio.

## Recursos del runtime de video ante errores

### Sintoma

Si el runtime fallaba después de inicializar COM o Media Foundation, podía salir sin liberar el reproductor, la ventana, el evento o la inicialización COM.

### Correccion

Guardas RAII liberan el reproductor, ventana, Media Foundation, evento y COM al salir tanto por éxito como por error. El bucle de mensajes también devuelve el error de `GetMessageW` para activar la limpieza normal.

## Smoke test lanzaba el harness en lugar de Mint

### Sintoma

El smoke test de video recibía `el runtime de Mint terminó al iniciar (exit code: 0)` aunque el binario de Mint podía iniciar el runtime.

### Causa

`current_exe()` dentro de un test de integración apunta al ejecutable del harness de Rust. El runtime copiaba y relanzaba ese harness, que no llama a `mint::app::run()` y termina normalmente.

### Correccion

El smoke test ahora invoca el ejecutable real mediante `CARGO_BIN_EXE_mint` tanto para `wallpaper` como para `restore-wallpaper`. La restauración se intenta incluso si falla el comando de inicio.

## Callback COM migrado a #[implement] y auditoría unsafe (issue #20)

### Antes

`wallpaper_callback.rs` era COM hecho a mano: vtable estática, `QueryInterface`/`AddRef`/`Release` propios con `fetch_sub(Release)` sin barrera `Acquire` antes de liberar el objeto al llegar a cero.

### Revisión y corrección

- El callback migró al atributo `#[implement(IMFPMediaPlayerCallback)]` del crate `windows` (feature `implement`): la vtable, el conteo de referencias y QueryInterface los genera el crate con ordenación correcta. Ya no hay `Box::into_raw`/`from_raw` manuales ni ownership artesanal.
- El único `unsafe` restante en el archivo es desreferenciar el `MFP_EVENT_HEADER` dentro de `OnMediaPlayerEvent`, con guarda de nulo y comentario `SAFETY:` (por contrato de MF el header es válido durante la llamada).
- Tests unitarios verifican que el objeto generado responde QueryInterface por `IUnknown` y por `IMFPMediaPlayerCallback` conservando identidad, y que un evento nulo no crashea el handler.
- Toda la superficie `unsafe` restante vive en `src/fondos/runtime/`, cada bloque con su comentario `SAFETY:` de invariantes (ownership de handles, buffers locales durante llamadas síncronas, hilo apartamento COM). Excepciones documentadas fuera del runtime: `set_static_image()` en `fondos/windows.rs` y la lectura de batería en `miniconsultas/bateria`, ambas con su `SAFETY:`.
- La creación de la ventana del fondo ahora verifica `IsWindowVisible` tras mostrarla y falla con error claro si no quedó visible; si no hay capa válida del escritorio, el error ocurre antes de crear ventana alguna y el fondo estático previo se conserva (sin póster extraído; queda como mejora futura).

La verificación visual en escritorio real sigue el checklist de `docs/smoke-wallpaper.md`.
