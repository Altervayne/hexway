//! What the pointer and the keys do to the canvas's view: the wheel zooms
//! about the pointer with Ctrl and otherwise scrolls (Shift across), a drag
//! with the middle button or with Space held pans, and Ctrl with 0, 1, plus or
//! minus sets the zoom. None of it reaches the document.

// -- Crate Imports --
use super::EditorView;
use super::view::{SCROLL_STEP, ZoomStop};
use crate::render::LogicalPoint;

/// A key that sets the zoom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomKey {
    /// Ctrl+0: the whole still.
    Fit,
    /// Ctrl+1: one still pixel to one device pixel.
    Actual,
    /// Ctrl+plus and Ctrl+minus: a step along the menu's zooms.
    In,
    Out,
}

impl EditorView {
    /// Whether `at` is over the canvas itself: inside it, and under no menu
    /// drawn over it.
    pub fn over_canvas(&self, at: LogicalPoint) -> bool {
        self.zoom.canvas().contains(at) && self.target_at(at).is_none()
    }

    /// The wheel turned `notches` (up is positive) with the pointer at `at`:
    /// Ctrl zooms about it, else the view scrolls down the still, across it
    /// with Shift. Whether the view changed.
    pub fn wheel(&mut self, notches: f32, (control, shift): (bool, bool), at: LogicalPoint) -> bool {
        if !self.over_canvas(at) {
            return false;
        }
        if control {
            return self.zoom.wheel(notches, at);
        }
        let by = -notches * SCROLL_STEP;
        self.zoom.scroll(if shift { (by, 0.0) } else { (0.0, by) })
    }

    /// A zoom key was pressed.
    pub fn zoom_key(&mut self, key: ZoomKey) -> bool {
        match key {
            ZoomKey::Fit => self.zoom.choose(ZoomStop::Fit),
            ZoomKey::Actual => self.zoom.choose(ZoomStop::Percent(100)),
            ZoomKey::In => self.zoom.step(true),
            ZoomKey::Out => self.zoom.step(false),
        }
        true
    }

    /// A pan starts at `at`, when that is over the canvas: whether it did.
    pub fn begin_pan(&mut self, at: LogicalPoint) -> bool {
        let over = self.over_canvas(at);
        if over {
            self.zoom.begin_pan(at);
        }
        over
    }

    /// The pointer moved to `at`: the pan follows it. Whether the view moved.
    pub fn pan_to(&mut self, at: LogicalPoint) -> bool {
        self.zoom.pan_to(at)
    }

    /// The pan ends; whether one was going.
    pub fn end_pan(&mut self) -> bool {
        self.zoom.end_pan()
    }

    /// The window is on a screen of `dpi`: the zoom keeps its device-pixel
    /// meaning.
    pub fn set_dpi(&mut self, dpi: u32) {
        self.zoom.set_dpi(dpi);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::ZoomKey;
    use crate::config::EditorState;
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::ui::snap_editor::{EditorTarget, EditorView};

    fn view() -> EditorView {
        let mut view = EditorView::restored(&EditorState::default(), (4000, 3000), 96, true);
        view.zoom.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 });
        view
    }

    fn point(x: f32, y: f32) -> LogicalPoint {
        LogicalPoint { x, y }
    }

    #[test]
    fn ctrl_and_the_wheel_zoom_about_the_pointer_and_the_plain_wheel_scrolls_down_and_shift_across() {
        let mut view = view();
        let at = point(300.0, 200.0);
        assert!(view.wheel(1.0, (true, false), at));
        assert_eq!(view.zoom.percent(), 25, "Fit at 16 percent, a notch of 1.25 and the 25 percent floor");
        view.zoom_key(ZoomKey::Actual);
        let top = view.zoom.still_rect();
        assert!(view.wheel(-1.0, (false, false), at), "a notch down scrolls the still up");
        assert_eq!(view.zoom.still_rect().top, top.top - 48.0);
        assert!(view.wheel(1.0, (false, true), at), "Shift and a notch up scrolls the view left");
        assert_eq!(view.zoom.still_rect().left, top.left + 48.0);
    }

    #[test]
    fn the_wheel_does_nothing_off_the_canvas_or_under_a_menu() {
        let mut view = view();
        assert!(!view.wheel(1.0, (true, false), point(20.0, 200.0)), "over the rail");
        let menu = LogicalRect { left: 400.0, top: 300.0, right: 600.0, bottom: 500.0 };
        view.hits.push((menu, EditorTarget::ZoomNote));
        assert!(!view.wheel(1.0, (true, false), point(500.0, 400.0)), "over the zoom menu's plate");
        assert!(!view.begin_pan(point(500.0, 400.0)));
        assert!(view.begin_pan(point(300.0, 200.0)) && view.end_pan() && !view.end_pan());
    }

    #[test]
    fn ctrl_0_fits_ctrl_1_is_100_and_plus_and_minus_step() {
        let mut view = view();
        view.zoom_key(ZoomKey::Actual);
        assert_eq!(view.zoom.percent(), 100);
        view.zoom_key(ZoomKey::In);
        assert_eq!(view.zoom.percent(), 200);
        view.zoom_key(ZoomKey::Out);
        view.zoom_key(ZoomKey::Out);
        assert_eq!(view.zoom.percent(), 50);
        view.zoom_key(ZoomKey::Fit);
        assert!(view.zoom.is_fit());
    }
}
