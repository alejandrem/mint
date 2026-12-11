use std::sync::atomic::{AtomicU32, Ordering};
use windows::{
    Win32::Media::MediaFoundation::{
        IMFPMediaPlayerCallback, IMFPMediaPlayerCallback_Vtbl, MFP_EVENT_HEADER,
        MFP_EVENT_TYPE_ERROR, MFP_EVENT_TYPE_PLAY, MFP_EVENT_TYPE_PLAYBACK_ENDED,
    },
    core::{GUID, HRESULT, IUnknown, Interface},
};

#[repr(C)]
struct CallbackObject {
    vtable: *const IMFPMediaPlayerCallback_Vtbl,
    refs: AtomicU32,
}

static CALLBACK_VTABLE: IMFPMediaPlayerCallback_Vtbl = IMFPMediaPlayerCallback_Vtbl {
    base__: windows::core::IUnknown_Vtbl {
        QueryInterface: query,
        AddRef: add_ref,
        Release: release,
    },
    OnMediaPlayerEvent: on_event,
};

pub fn create() -> IMFPMediaPlayerCallback {
    let object = Box::new(CallbackObject {
        vtable: &CALLBACK_VTABLE,
        refs: AtomicU32::new(1),
    });
    unsafe { IMFPMediaPlayerCallback::from_raw(Box::into_raw(object).cast()) }
}

unsafe extern "system" fn query(
    this: *mut std::ffi::c_void,
    iid: *const GUID,
    out: *mut *mut std::ffi::c_void,
) -> HRESULT {
    if iid.is_null() || out.is_null() {
        return HRESULT(0x80004003u32 as i32);
    }
    let iid = unsafe { &*iid };
    if iid == &IUnknown::IID || iid == &IMFPMediaPlayerCallback::IID {
        unsafe {
            *out = this;
            add_ref(this);
        }
        HRESULT(0)
    } else {
        unsafe {
            *out = std::ptr::null_mut();
        }
        HRESULT(0x80004002u32 as i32)
    }
}

unsafe extern "system" fn add_ref(this: *mut std::ffi::c_void) -> u32 {
    unsafe { &*(this as *const CallbackObject) }
        .refs
        .fetch_add(1, Ordering::Relaxed)
        + 1
}

unsafe extern "system" fn release(this: *mut std::ffi::c_void) -> u32 {
    let object = unsafe { &*(this as *const CallbackObject) };
    let refs = object.refs.fetch_sub(1, Ordering::Release) - 1;
    if refs == 0 {
        unsafe {
            drop(Box::from_raw(this as *mut CallbackObject));
        }
    }
    refs
}

unsafe extern "system" fn on_event(_: *mut std::ffi::c_void, event: *const MFP_EVENT_HEADER) {
    unsafe {
        if !event.is_null() {
            match (*event).eEventType {
                MFP_EVENT_TYPE_PLAY => super::runtime_ipc::report_startup("playing"),
                MFP_EVENT_TYPE_ERROR => super::runtime_ipc::report_startup(&format!(
                    "Media Foundation error: 0x{:08X}",
                    (*event).hrEvent.0 as u32
                )),
                MFP_EVENT_TYPE_PLAYBACK_ENDED => {
                    if let Some(player) = (*event).pMediaPlayer.as_ref() {
                        let _ = player.Stop();
                        let _ = player.Play();
                    }
                }
                _ => {}
            }
        }
    }
}
