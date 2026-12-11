use windows::{
    Win32::Media::MediaFoundation::{
        IMFPMediaPlayerCallback, IMFPMediaPlayerCallback_Impl, MFP_EVENT_HEADER,
        MFP_EVENT_TYPE_ERROR, MFP_EVENT_TYPE_PLAY, MFP_EVENT_TYPE_PLAYBACK_ENDED,
    },
    core::implement,
};

// El conteo de referencias, la vtable y QueryInterface los genera
// #[implement] con el orden de memoria correcto; a mano solo queda leer
// el header del evento, que es lo que el trait no abstrae.
#[implement(IMFPMediaPlayerCallback)]
struct CallbackObject;

impl IMFPMediaPlayerCallback_Impl for CallbackObject {
    fn OnMediaPlayerEvent(&self, event: *const MFP_EVENT_HEADER) {
        // SAFETY: por contrato de IMFPMediaPlayerCallback, MF pasa un
        // MFP_EVENT_HEADER válido durante esta llamada; aun así se filtra
        // el nulo antes de crear la referencia, que solo vive en la llamada.
        let Some(event) = (unsafe { event.as_ref() }) else {
            return;
        };
        match event.eEventType {
            MFP_EVENT_TYPE_PLAY => super::runtime_ipc::report_startup("playing"),
            MFP_EVENT_TYPE_ERROR => super::runtime_ipc::report_startup(&format!(
                "Media Foundation error: 0x{:08X}",
                event.hrEvent.0 as u32
            )),
            MFP_EVENT_TYPE_PLAYBACK_ENDED => {
                if let Some(player) = event.pMediaPlayer.as_ref() {
                    // SAFETY: el player viene en el evento de MF durante
                    // esta llamada; Stop/Play van en el hilo del callback.
                    let _ = unsafe { player.Stop() };
                    let _ = unsafe { player.Play() };
                }
            }
            _ => {}
        }
    }
}

pub fn create() -> IMFPMediaPlayerCallback {
    CallbackObject.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::{IUnknown, Interface};

    #[test]
    fn generated_object_answers_query_interface_for_callback_and_unknown() {
        let callback = create();
        let unknown: IUnknown = callback.cast().expect("IUnknown cast");
        let back: IMFPMediaPlayerCallback = unknown.cast().expect("IMFPMediaPlayerCallback cast");
        assert_eq!(
            Interface::as_raw(&back),
            Interface::as_raw(&callback),
            "QI por la misma interfaz debe dar el mismo puntero de identidad"
        );
    }

    #[test]
    fn null_event_does_not_crash_the_handler() {
        let callback = create();
        // SAFETY: el contrato del trait acepta el puntero crudo; probamos
        // justo la guarda de nulo pasando nullptr.
        unsafe {
            callback.OnMediaPlayerEvent(std::ptr::null());
        }
    }
}
