//! What the pointer and the keys do to the canvas's view: the wheel zooms
//! about the pointer with Ctrl and otherwise scrolls (Shift across), a drag
//! with the middle button or with Space held pans, and Ctrl with 0, 1, plus or
//! minus sets the zoom. None of that reaches the document. A press with a
//! drawing tool armed starts a drag instead: it follows the pointer in still
//! pixels, whole ones from 100 percent up and never past the still's edge,
//! and ends as the mark for the window to add. A press with Select armed
//! selects and drags instead (`select`).

// -- Crate Imports --
use super::EditorView;
use super::gesture::Gesture;
use super::tools::{NewMark, draws};
use super::view::{SCROLL_STEP, ZoomStop};
use crate::config::EditorTool;
use crate::render::LogicalPoint;
use crate::screen_tools::StillPoint;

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
    /// Whether `at` is over the canvas itself: inside it, under no menu drawn
    /// over it, and with no custom ink's popup open, which a press closes.
    pub fn over_canvas(&self, at: LogicalPoint) -> bool {
        self.zoom.canvas().contains(at) && self.target_at(at).is_none() && self.ink_popup.is_none()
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

    /// A pan starts at `at`, when that is over the canvas and no mark is in
    /// the making: whether it did.
    pub fn begin_pan(&mut self, at: LogicalPoint) -> bool {
        let over = self.over_canvas(at) && self.gesture.is_none();
        if over {
            self.zoom.begin_pan(at);
            self.space_panned();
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

    // ===================
    //  Drawing: a drag of the armed tool.
    // ===================

    /// The still point under `at`: a whole pixel from 100 percent up, and
    /// inside the part of the still that shows.
    pub(super) fn still_point(&self, at: LogicalPoint) -> StillPoint {
        let (x, y) = self.zoom.still_at(at);
        let whole = self.zoom.zoom() >= 1.0;
        let ((left, top), (width, height)) = self.zoom.shown();
        let settle = |value: f32, (low, size): (u32, u32)| (if whole { value.round() } else { value }).clamp(low as f32, (low + size) as f32);
        StillPoint { x: settle(x, (left, width)), y: settle(y, (top, height)) }
    }

    /// A drag starts at `at`, when a drawing tool or Hide is armed, no menu
    /// is open and the pointer is over the still itself: whether it did. The
    /// tool, ink and width are those of this press. With Crop armed the drag
    /// is the crop rectangle's.
    pub fn begin_mark(&mut self, at: LogicalPoint) -> bool {
        if self.tool == EditorTool::Crop {
            return self.begin_crop(at);
        }
        let starts = draws(self.tool)
            && !self.menu_open
            && !self.zoom_menu_open
            && self.over_canvas(at)
            && self.zoom.still_rect().contains(at);
        if starts {
            self.note = None;
            self.selection.clear();
            self.grip = None;
            let gesture = Gesture::begin(self.tool, self.line, self.brush(), self.still, self.still_point(at));
            self.gesture = Some(gesture.pixelating(self.pixelated_block()));
        }
        starts
    }

    /// Shift went down or up: whether a mark in the making, a crop or a drag
    /// of the selection changed.
    pub fn hold_shift(&mut self, shift: bool) -> bool {
        self.gesture.as_mut().is_some_and(|gesture| gesture.hold_shift(shift)) | self.hold_crop_shift(shift) | self.hold_drag_shift(shift)
    }

    /// The pointer moved to `at` with Shift held or not: whether the mark
    /// in the making, or the crop, changed.
    pub fn drag_mark(&mut self, at: LogicalPoint, shift: bool) -> bool {
        let at = self.still_point(at);
        self.drag_crop(at, shift) | self.gesture.as_mut().is_some_and(|gesture| gesture.drag(at, shift))
    }

    /// The drag ends at `at`: the mark it made, if it made one. The tool
    /// stays armed. A crop drag ends in the rectangle, which makes no mark.
    pub fn end_mark(&mut self, at: LogicalPoint, shift: bool) -> Option<NewMark> {
        self.end_crop(self.still_point(at), shift);
        let mut gesture = self.gesture.take()?;
        gesture.drag(self.still_point(at), shift);
        gesture.made()
    }

    /// Whether a drag of a mark or of the crop is going.
    pub fn holds_mark(&self) -> bool {
        self.gesture.is_some() || self.crop.holds()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::ZoomKey;
    use crate::config::{EditorInk, EditorState, EditorTool};
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::screen_tools::{Mark, MarkKind, Pixel, Refusal, StillRect};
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

    /// A view of a 400 x 300 still at 100 percent, its middle under (526.5, 346.5).
    fn drawing(tool: EditorTool) -> EditorView {
        let mut view = EditorView::restored(&EditorState::default(), (400, 300), 96, true);
        view.zoom.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 });
        view.tool = tool;
        view
    }

    #[test]
    fn a_drag_with_a_drawing_tool_ends_as_a_mark_in_still_pixels_and_the_tool_stays_armed() {
        let mut view = drawing(EditorTool::Rectangle);
        assert!(view.begin_mark(point(526.5, 346.5)) && view.holds_mark());
        assert!(view.drag_mark(point(626.4, 396.6), false));
        let Some(Mark { kind, .. }) = view.preview() else { panic!("a mark in the making") };
        assert_eq!(kind, MarkKind::Rectangle { bounds: StillRect { left: 200.0, top: 150.0, right: 300.0, bottom: 200.0 } }, "whole still pixels");
        let made = view.end_mark(point(626.5, 396.5), false).expect("a rectangle");
        assert_eq!(made.kind, kind);
        assert_eq!((made.width, view.tool), (4.0, EditorTool::Rectangle));
        assert!(!view.holds_mark() && view.preview().is_none());
        assert!(view.end_mark(point(700.0, 400.0), false).is_none(), "no drag, no mark");
    }

    #[test]
    fn a_drag_past_the_still_stops_at_its_edge_and_a_click_makes_no_box() {
        let mut view = drawing(EditorTool::Ellipse);
        assert!(view.begin_mark(point(526.5, 346.5)));
        let made = view.end_mark(point(5000.0, -5000.0), false).expect("an ellipse");
        assert_eq!(made.kind, MarkKind::Ellipse { bounds: StillRect { left: 200.0, top: 0.0, right: 400.0, bottom: 150.0 } });
        assert!(view.begin_mark(point(526.5, 346.5)));
        assert!(view.end_mark(point(526.5, 346.5), false).is_none(), "a click");
        assert!(!view.holds_mark(), "and the drag is over");
    }

    #[test]
    fn a_press_starts_no_drag_off_the_canvas_under_a_menu_or_with_another_tool() {
        let mut view = drawing(EditorTool::Pen);
        assert!(!view.begin_mark(point(20.0, 200.0)), "over the rail");
        let menu = LogicalRect { left: 400.0, top: 300.0, right: 600.0, bottom: 500.0 };
        view.hits.push((menu, EditorTarget::ZoomNote));
        assert!(!view.begin_mark(point(500.0, 400.0)), "over the zoom menu's plate");
        view.hits.clear();
        view.menu_open = true;
        assert!(!view.begin_mark(point(500.0, 400.0)), "Done's menu is open: the press only closes it");
        view.menu_open = false;
        for tool in [EditorTool::Select, EditorTool::Text] {
            view.tool = tool;
            assert!(!view.begin_mark(point(500.0, 400.0)), "{tool:?}");
        }
        assert!(!view.holds_mark() && !view.drag_mark(point(510.0, 410.0), false));
    }

    #[test]
    fn a_press_in_the_margin_round_the_still_makes_no_mark_and_a_pan_cannot_start_during_a_drag() {
        let mut view = drawing(EditorTool::Rectangle);
        assert!(view.over_canvas(point(60.0, 100.0)) && !view.begin_mark(point(60.0, 100.0)), "the grey margin");
        assert!(!view.holds_mark());
        assert!(view.begin_mark(point(526.5, 346.5)));
        assert!(!view.begin_pan(point(526.5, 346.5)), "a middle press during a drag");
        assert!(!view.end_pan());
    }

    #[test]
    fn shift_pressed_with_the_pointer_still_changes_the_mark_in_the_making_and_the_press_keeps_its_ink() {
        let mut view = drawing(EditorTool::Rectangle);
        assert!(!view.hold_shift(true), "no drag, nothing to repaint");
        view.begin_mark(point(526.5, 346.5));
        view.drag_mark(point(626.5, 376.5), false);
        view.tool = EditorTool::Pen;
        view.ink = EditorInk::Blue;
        assert!(view.hold_shift(true) && !view.hold_shift(true));
        let Some(Mark { kind, ink, width, .. }) = view.preview() else { panic!("a mark in the making") };
        assert_eq!(kind, MarkKind::Rectangle { bounds: StillRect { left: 200.0, top: 150.0, right: 300.0, bottom: 250.0 } }, "squared");
        assert_eq!((ink, width), (Pixel { red: 0xF2, green: 0x8C, blue: 0x28 }, 4.0), "the orange of the press, not the blue chosen since");
    }

    #[test]
    fn a_refused_mark_is_named_in_the_status_bar_until_the_next_drag() {
        let mut view = drawing(EditorTool::Step);
        assert!(view.refused(Refusal::Steps) && view.refused(Refusal::Marks));
        assert!(!view.refused(Refusal::NotFinite) && view.note.is_none());
        view.refused(Refusal::Steps);
        assert!(view.begin_mark(point(526.5, 346.5)) && view.note.is_none());
    }

    #[test]
    fn escape_and_a_lost_capture_drop_the_mark_in_the_making() {
        let mut view = drawing(EditorTool::Arrow);
        view.begin_mark(point(526.5, 346.5));
        assert!(view.escape() && !view.holds_mark());
        view.begin_mark(point(526.5, 346.5));
        assert!(view.let_go() && !view.holds_mark());
        assert!(!view.escape(), "nothing left to close");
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
