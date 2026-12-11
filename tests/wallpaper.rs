#[path = "wallpaper/desktop_flow.rs"]
mod desktop_flow;
#[cfg(windows)]
#[path = "wallpaper/dpi_awareness.rs"]
mod dpi_awareness;
#[path = "wallpaper/flow.rs"]
mod flow;
#[path = "wallpaper/static_replacement.rs"]
mod static_replacement;
