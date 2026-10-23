//! The logo a window's caption shows: the program's icon resource at the
//! hinted side for the window's scale, read once per side and kept, then
//! uploaded whenever the render device does not hold it, so a rebuilt device
//! or a trimmed image cache gets it back on the next draw. A program that
//! carries no icon keeps nothing, and the caption draws the vector logo, as
//! it does past the largest hinted side.

// -- Crate Imports --
use crate::platform::{ImagePixels, own_icon_pixels};
use crate::render::{DpiScale, RenderDevice};
use crate::ui::{caption_logo_pixels, logo_image_key};

/// The caption logo's pixels, as last read.
#[derive(Default)]
pub(crate) struct CaptionLogo {
    /// The side read, and its pixels when the program carries the icon.
    read: Option<(u32, Option<ImagePixels>)>,
}

impl CaptionLogo {
    /// Put the logo for a window at `dpi` on `render_device` unless it holds
    /// it already. Call before each draw.
    pub(crate) fn upload_for(&mut self, dpi: u32, render_device: &RenderDevice) {
        // Past the largest hinted side the caption draws the vector logo.
        let Some(side) = caption_logo_pixels(DpiScale::from_dots_per_inch(dpi)) else {
            return;
        };
        let key = logo_image_key(side);
        if render_device.holds_image(key) {
            return;
        }
        if let Some(pixels) = self.pixels_at(side, own_icon_pixels)
            && let Err(error) = render_device.upload_image(key, pixels)
        {
            eprintln!("hexway: the caption's logo could not be uploaded: {error}");
        }
    }

    /// The pixels at `side`, read with `read` only when the side changed: a
    /// program without the icon is not asked again at the same side.
    fn pixels_at(&mut self, side: u32, read: impl FnOnce(u32) -> Option<ImagePixels>) -> Option<&ImagePixels> {
        if self.read.as_ref().map(|(read_side, _)| *read_side) != Some(side) {
            self.read = Some((side, read(side)));
        }
        self.read.as_ref().and_then(|(_, pixels)| pixels.as_ref())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::CaptionLogo;
    use crate::platform::ImagePixels;
    use std::cell::Cell;

    fn square(side: u32) -> Option<ImagePixels> {
        ImagePixels::new(side, side, vec![0; side as usize * side as usize * 4])
    }

    #[test]
    fn a_side_is_read_once_and_read_again_only_for_a_new_side() {
        let reads = Cell::new(0);
        let read = |side: u32| {
            reads.set(reads.get() + 1);
            square(side)
        };
        let mut logo = CaptionLogo::default();
        assert_eq!(logo.pixels_at(20, read).map(ImagePixels::width), Some(20));
        assert_eq!(logo.pixels_at(20, read).map(ImagePixels::width), Some(20));
        assert_eq!(reads.get(), 1, "kept for a rebuilt device");
        assert_eq!(logo.pixels_at(30, read).map(ImagePixels::width), Some(30));
        assert_eq!(reads.get(), 2);
    }

    #[test]
    fn a_program_without_the_icon_keeps_nothing_and_is_not_asked_again() {
        let reads = Cell::new(0);
        let missing = |_side: u32| {
            reads.set(reads.get() + 1);
            None
        };
        let mut logo = CaptionLogo::default();
        assert!(logo.pixels_at(24, missing).is_none(), "the caption falls back to the vector logo");
        assert!(logo.pixels_at(24, missing).is_none());
        assert_eq!(reads.get(), 1);
        assert!(logo.pixels_at(36, missing).is_none());
        assert_eq!(reads.get(), 2, "a new scale asks again");
    }
}
