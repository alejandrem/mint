mod modo;
pub(crate) mod runtime;
mod webp;
mod windows;

pub use modo::{FitMode, load_mode, save_mode};

pub use runtime::initialize_dpi_awareness;
pub use windows::restore;
pub use windows::{MediaKind, WallpaperTarget, apply, apply_with, restore_with};
