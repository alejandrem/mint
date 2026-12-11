pub(crate) mod runtime;
mod webp;
mod windows;

pub use runtime::initialize_dpi_awareness;
pub use windows::restore;
pub use windows::{MediaKind, WallpaperTarget, apply, apply_with, restore_with};
