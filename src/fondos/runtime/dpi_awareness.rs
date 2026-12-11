/// Marca el proceso como DPI-aware por monitor. Debe llamarse antes de
/// crear cualquier ventana (lo hace `main` al arrancar).
pub fn initialize() {
    #[cfg(windows)]
    // SAFETY: sin punteros; la API solo fija el contexto DPI del proceso y
    // `main` la llama antes de crear cualquier ventana, como exige Windows.
    unsafe {
        use windows::Win32::UI::HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
        };
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}
