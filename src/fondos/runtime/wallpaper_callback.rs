use std::sync::{Arc, Mutex};

use windows::{
    Win32::Media::MediaFoundation::{
        IMFPMediaPlayerCallback, IMFPMediaPlayerCallback_Impl, MF_E_INVALIDMEDIATYPE,
        MF_E_TOPO_CODEC_NOT_FOUND, MF_E_UNSUPPORTED_FORMAT, MFP_EVENT_HEADER, MFP_EVENT_TYPE_ERROR,
        MFP_EVENT_TYPE_PLAY, MFP_EVENT_TYPE_PLAYBACK_ENDED,
    },
    core::{HRESULT, implement},
};

/// Traduce un HRESULT de Media Foundation a un mensaje accionable en
/// español, conservando el código hex como detalle entre paréntesis.
pub(super) fn mensaje_error_mf(hr: HRESULT) -> String {
    let description = if hr == MF_E_TOPO_CODEC_NOT_FOUND {
        "códec no soportado: instala las extensiones de video de Windows o convierte el archivo"
    } else if hr == MF_E_INVALIDMEDIATYPE {
        "formato de medio no válido: el archivo está dañado o usa un formato no compatible"
    } else if hr == MF_E_UNSUPPORTED_FORMAT {
        "formato no soportado por Media Foundation: convierte el archivo a MP4"
    } else {
        "error de Media Foundation al reproducir el video"
    };
    format!("{description} (0x{:08X})", hr.0 as u32)
}

// El conteo de referencias, la vtable y QueryInterface los genera
// #[implement] con el orden de memoria correcto; a mano solo queda leer
// el header del evento, que es lo que el trait no abstrae.
/// Estado que comparten el callback de Media Foundation (hilo de MF) y
/// el message loop (hilo principal): primer error post-arranque, fin de
/// pista pendiente de resolver por el loop, y pausa deseada por el loop.
#[derive(Default)]
pub(super) struct CallbackState {
    pub failure: Option<String>,
    pub ended: bool,
    pub desired_paused: bool,
}

pub(super) type SharedCallbackState = Arc<Mutex<CallbackState>>;

#[implement(IMFPMediaPlayerCallback)]
struct CallbackObject {
    state: SharedCallbackState,
}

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
            MFP_EVENT_TYPE_ERROR => {
                let message = mensaje_error_mf(event.hrEvent);
                if let Ok(mut state) = self.state.lock()
                    && state.failure.is_none()
                {
                    state.failure = Some(message.clone());
                }
                // Solo para el handshake de arranque: si el padre ya no
                // espera, la guarda de report_startup lo descarta y el
                // estado compartido es lo que salva al runtime.
                super::runtime_ipc::report_startup(&message);
            }
            MFP_EVENT_TYPE_PLAYBACK_ENDED => {
                if let Some(player) = event.pMediaPlayer.as_ref() {
                    let desired_paused = self
                        .state
                        .lock()
                        .map(|mut state| {
                            state.ended = true;
                            state.desired_paused
                        })
                        .unwrap_or(false);
                    // SAFETY: el player viene en el evento de MF durante
                    // esta llamada. Si el loop quiere pausa, solo se detiene
                    // y el fin queda pendiente en el estado para reanudar al
                    // salir de pantalla completa; si no, se reinicia aquí.
                    let _ = unsafe { player.Stop() };
                    if !desired_paused {
                        let _ = unsafe { player.Play() };
                        if let Ok(mut state) = self.state.lock() {
                            state.ended = false;
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

pub fn create_with_state(state: SharedCallbackState) -> IMFPMediaPlayerCallback {
    CallbackObject { state }.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::{IUnknown, Interface};

    #[test]
    fn generated_object_answers_query_interface_for_callback_and_unknown() {
        let callback = create_with_state(Arc::new(Mutex::new(CallbackState::default())));
        let unknown: IUnknown = callback.cast().expect("IUnknown cast");
        let back: IMFPMediaPlayerCallback = unknown.cast().expect("IMFPMediaPlayerCallback cast");
        assert_eq!(
            Interface::as_raw(&back),
            Interface::as_raw(&callback),
            "QI por la misma interfaz debe dar el mismo puntero de identidad"
        );
    }

    #[test]
    fn mf_errors_are_translated_keeping_the_hex_code() {
        let codec = mensaje_error_mf(MF_E_TOPO_CODEC_NOT_FOUND);
        assert!(codec.contains("códec no soportado"), "{codec}");
        assert!(codec.contains("0xC00D5212"), "{codec}");
        let invalid = mensaje_error_mf(MF_E_INVALIDMEDIATYPE);
        assert!(invalid.contains("no válido"), "{invalid}");
        let unknown = mensaje_error_mf(HRESULT(0x8000FFFFu32 as i32));
        assert!(unknown.contains("error de Media Foundation"), "{unknown}");
        assert!(unknown.contains("0x8000FFFF"), "{unknown}");
    }

    #[test]
    fn error_event_records_the_failure_in_shared_state() {
        let failure = Arc::new(Mutex::new(CallbackState::default()));
        let callback = create_with_state(Arc::clone(&failure));
        let header = MFP_EVENT_HEADER {
            eEventType: MFP_EVENT_TYPE_ERROR,
            hrEvent: MF_E_TOPO_CODEC_NOT_FOUND,
            ..Default::default()
        };
        // SAFETY: header local válido durante la llamada al handler.
        unsafe {
            callback.OnMediaPlayerEvent(&header);
        }
        let recorded = failure
            .lock()
            .unwrap()
            .failure
            .clone()
            .expect("debe registrar la falla");
        assert!(recorded.contains("códec no soportado"), "{recorded}");
        assert!(recorded.contains("0xC00D5212"), "{recorded}");
    }

    #[test]
    fn null_event_does_not_crash_the_handler() {
        let callback = create_with_state(Arc::new(Mutex::new(CallbackState::default())));
        // SAFETY: el contrato del trait acepta el puntero crudo; probamos
        // justo la guarda de nulo pasando nullptr.
        unsafe {
            callback.OnMediaPlayerEvent(std::ptr::null());
        }
    }
}
