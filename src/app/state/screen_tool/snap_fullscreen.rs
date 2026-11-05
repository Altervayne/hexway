//! Hexsnap over an app in exclusive fullscreen: that screen is taken whole,
//! with no overlay over the app, and the focus goes back at once. The chip
//! says so on another screen, as no window may show over the app; a screen
//! the grab read black is refused as the other tools are.

// -- Crate Imports --
use super::super::AppState;
use super::snap_cut::cut_image;
use crate::platform::{ForeignWindow, ImagePixels, Monitor, ScreenRectangle};
use crate::screen_tools::{FrameSet, VirtualRect};

/// Whether a grab came back black: every pixel's colour is zero.
pub(super) fn reads_black(image: &ImagePixels) -> bool {
    image.bytes().chunks_exact(4).all(|pixel| pixel[..3] == [0, 0, 0])
}

impl AppState {
    /// Take the fullscreen app's `screen` whole from `frames`, among the
    /// `monitors` there are, and give the focus back to `return_to`.
    pub(super) fn take_fullscreen(
        &mut self,
        frames: &FrameSet<ImagePixels>,
        (screen, monitors): (ScreenRectangle, &[Monitor]),
        return_to: Option<ForeignWindow>,
    ) {
        let area = VirtualRect { left: screen.left, top: screen.top, right: screen.right, bottom: screen.bottom };
        let image = cut_image(frames, Some(area));
        self.abandon_grab(return_to);
        match image.filter(|image| !reads_black(image)) {
            Some(image) => {
                let elsewhere = monitors.iter().find(|monitor| monitor.bounds != screen);
                self.begin_capture(image, (None, true), elsewhere.map(|monitor| (monitor.bounds, monitor.dpi)));
            }
            None => {
                eprintln!("hexway: the fullscreen app's screen was read black, so nothing was captured");
                self.say_beside_fullscreen();
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::reads_black;
    use crate::platform::ImagePixels;

    #[test]
    fn a_black_grab_is_told_from_a_dark_one() {
        let black = ImagePixels::new(2, 1, vec![0, 0, 0, 255, 0, 0, 0, 255]).unwrap();
        let dark = ImagePixels::new(2, 1, vec![0, 0, 0, 255, 1, 0, 0, 255]).unwrap();
        assert!(reads_black(&black), "refused, as the other tools are");
        assert!(!reads_black(&dark), "one lit pixel is a picture, taken whole");
    }
}
