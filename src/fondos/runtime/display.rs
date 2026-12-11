#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplaySize {
    pub width: i32,
    pub height: i32,
}

pub fn physical_size(width: i32, height: i32) -> Option<DisplaySize> {
    (width > 0 && height > 0).then_some(DisplaySize { width, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_physical_full_hd_dimensions_with_display_scaling() {
        assert_eq!(
            physical_size(1920, 1080),
            Some(DisplaySize {
                width: 1920,
                height: 1080
            })
        );
    }

    #[test]
    fn rejects_missing_display_dimensions() {
        assert_eq!(physical_size(0, 1080), None);
        assert_eq!(physical_size(1920, -1), None);
    }
}
