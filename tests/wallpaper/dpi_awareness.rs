#[test]
fn process_uses_per_monitor_v2_dpi_awareness_before_window_creation() {
    mint::fondos::initialize_dpi_awareness();
    let actual = unsafe { windows_sys::Win32::UI::HiDpi::GetThreadDpiAwarenessContext() };
    let expected = windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2;
    assert_ne!(
        unsafe { windows_sys::Win32::UI::HiDpi::AreDpiAwarenessContextsEqual(actual, expected) },
        0
    );
}
