use windows::Win32::UI::HiDpi::{
    AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    GetThreadDpiAwarenessContext,
};

#[test]
fn process_uses_per_monitor_v2_dpi_awareness_before_window_creation() {
    mint::fondos::initialize_dpi_awareness();
    let actual = unsafe { GetThreadDpiAwarenessContext() };
    let expected = DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2;
    assert!(unsafe { AreDpiAwarenessContextsEqual(actual, expected) }.as_bool());
}
