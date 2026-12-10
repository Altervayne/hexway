//! The size the player decodes a video at: the picture as drawn, in device
//! pixels, never more than the recording's own and always even. A window
//! opens at Fit, so its first size comes from the zoom Fit would take in the
//! window's canvas, before any frame was drawn.

// -- Crate Imports --
use crate::render::LogicalSize;
use crate::ui::snap_editor::layout::{EDITOR_CAPTION_HEIGHT, EditorFrame, VIDEO_DOCK};
use crate::ui::snap_editor::view::ZoomView;

/// A picture of `still` pixels drawn at `zoom` device pixels to a pixel of
/// it: each side rounded, brought down to even, held between 2 and the
/// recording's own.
pub fn picture_size(still: (u32, u32), zoom: f32) -> (u32, u32) {
    let side = |pixels: u32| (((pixels as f32 * zoom).round() as u32) & !1).min(pixels & !1).max(2);
    (side(still.0), side(still.1))
}

/// The size to decode a video of `still` pixels at, for a window `window`
/// across on a screen of `dpi`, which shows it at Fit.
pub fn open_picture(still: (u32, u32), dpi: u32, window: LogicalSize) -> (u32, u32) {
    let mut zoom = ZoomView::new(still, dpi);
    zoom.set_canvas(EditorFrame::of(window, EDITOR_CAPTION_HEIGHT, VIDEO_DOCK).canvas);
    picture_size(still, zoom.zoom())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{open_picture, picture_size};
    use crate::render::LogicalSize;

    #[test]
    fn a_picture_is_rounded_to_even_sides_and_never_larger_than_the_recording() {
        assert_eq!(picture_size((1920, 1080), 1.0), (1920, 1080));
        assert_eq!(picture_size((1920, 1080), 0.5), (960, 540));
        assert_eq!(picture_size((1920, 1080), 0.6917), (1328, 746), "an odd side comes down to even");
        assert_eq!(picture_size((1920, 1080), 8.0), (1920, 1080), "a deep zoom does not decode past the recording");
        assert_eq!(picture_size((1921, 1081), 1.0), (1920, 1080), "an odd recording");
    }

    #[test]
    fn a_picture_is_never_under_two_pixels_a_side() {
        assert_eq!(picture_size((1920, 1080), 0.0), (2, 2));
        assert_eq!(picture_size((64, 64), 0.01), (2, 2));
    }

    #[test]
    fn a_window_that_opens_at_fit_decodes_at_the_picture_it_will_draw() {
        // 1888 x 1008: the canvas is 1835 x 781, and 24 DIPs are kept round the picture.
        let size = open_picture((1920, 1080), 96, LogicalSize { width: 1888.0, height: 1008.0 });
        assert_eq!(size, (1302, 732));
        let large = open_picture((1920, 1080), 96, LogicalSize { width: 3000.0, height: 2000.0 });
        assert_eq!(large, (1920, 1080), "Fit never passes 100 percent");
    }
}
