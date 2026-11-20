//! Hexspan's tool over one session: its mode, whether ends snap, the unit it
//! reads in, and the one measurement it shows. It folds the session's
//! intents into what to draw and what to copy. Spacing follows the pointer,
//! and a click copies the pair under it; Line and Box take a press, a drag
//! and a release and keep what they measured, which a click, Enter or Ctrl+C
//! copies. A copy ends the session unless Shift was held. Snapping is the
//! remembered mode the bar's magnet button and S turn off or on; Ctrl held
//! inverts it for the gesture (`magnetism`). A measurement stays on the
//! screen it began on.

// -- Crate Imports --
use super::super::magnetism::effective_snapping;
use super::super::session::frame_set::{FrameSet, VirtualPoint, VirtualRect};
use super::super::session::session_state::Intent;
use super::copy_text::copy_text;
use super::measure::{BoxMeasure, LineMeasure, SnappedPoint, drag_end, snap_point, snap_reach, spacing_at};
use super::shown::{Measured, Shown, edges_of};
use super::units::Unit;

/// What Hexspan measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Spacing,
    Line,
    Box,
}

impl Mode {
    /// The modes in the order the bar shows them, which Tab follows.
    pub const ALL: [Mode; 3] = [Mode::Spacing, Mode::Line, Mode::Box];

    pub fn index(self) -> usize {
        Mode::ALL.iter().position(|mode| *mode == self).unwrap_or(0)
    }
}

/// The keys held with a pointer event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
}

/// What the host does after the tool heard something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpanAction {
    Nothing,
    Redraw,
    /// Copy `text`, then end the session when `close`.
    Copy { text: String, close: bool },
}

/// A drag under way: its first end, and the screen and DPI it began on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Drag {
    from: SnappedPoint,
    screen: VirtualRect,
    dpi: u32,
}

/// Hexspan's state over one session.
#[derive(Clone, Debug, PartialEq)]
pub struct SpanTool {
    mode: Mode,
    unit: Unit,
    snapping: bool,
    shown: Option<Shown>,
    drag: Option<Drag>,
    pointer: Option<VirtualPoint>,
    clamped: bool,
}

impl SpanTool {
    pub fn new(mode: Mode, unit: Unit, snapping: bool) -> SpanTool {
        SpanTool {
            mode,
            unit,
            snapping,
            shown: None,
            drag: None,
            pointer: None,
            clamped: false,
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn unit(&self) -> Unit {
        self.unit
    }

    /// The remembered snapping mode, which Ctrl inverts for a gesture.
    pub fn snapping(&self) -> bool {
        self.snapping
    }

    pub fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    /// Where guides cross: the pointer, while Line or Box aims at nothing.
    pub fn guides_at(&self) -> Option<VirtualPoint> {
        let aiming = self.mode != Mode::Spacing && self.shown.is_none() && self.drag.is_none();
        self.pointer.filter(|_| aiming)
    }

    /// Whether the last end dragged met the edge of its screen.
    pub fn clamped(&self) -> bool {
        self.clamped
    }

    #[cfg(test)]
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Fold one of the session's intents in, with the keys held then.
    pub fn on_intent<Pixels: AsRef<[u8]>>(
        &mut self,
        intent: Intent,
        modifiers: Modifiers,
        frames: &FrameSet<Pixels>,
    ) -> SpanAction {
        let spacing = self.mode == Mode::Spacing;
        match intent {
            Intent::Aim { at } => self.aim(at, frames),
            Intent::Click { at, shift } => self.click(at, shift, frames),
            Intent::DragStarted { to, .. } | Intent::DragMoved { to, .. } if spacing => self.aim(to, frames),
            Intent::DragEnded { to, .. } if spacing => self.aim(to, frames),
            Intent::DragStarted { from, to } => {
                self.begin(from, modifiers, frames);
                self.follow(to, modifiers, frames)
            }
            Intent::DragMoved { to, .. } => self.follow(to, modifiers, frames),
            Intent::DragEnded { to, .. } => {
                let action = self.follow(to, modifiers, frames);
                self.drag = None;
                action
            }
            Intent::DragDropped => {
                self.drag = None;
                self.clamped = false;
                if !spacing {
                    self.shown = None;
                }
                SpanAction::Redraw
            }
            Intent::Nothing | Intent::Press { .. } | Intent::Close(_) => SpanAction::Nothing,
        }
    }

    /// Measure in `mode` from now; what was measured goes. Returns whether
    /// it changed.
    pub fn set_mode<Pixels: AsRef<[u8]>>(&mut self, mode: Mode, frames: &FrameSet<Pixels>) -> bool {
        if mode == self.mode || self.drag.is_some() {
            return false;
        }
        self.mode = mode;
        self.shown = None;
        self.clamped = false;
        if let Some(at) = self.pointer {
            self.aim(at, frames);
        }
        true
    }

    /// The mode after this one, the first after the last.
    pub fn next_mode(&self) -> Mode {
        Mode::ALL[(self.mode.index() + 1) % Mode::ALL.len()]
    }

    /// Turn the remembered snapping mode off, or on again; returns the new mode.
    pub fn toggle_snapping(&mut self) -> bool {
        self.snapping = !self.snapping;
        self.snapping
    }

    /// Read in `unit` from now. Returns whether it changed.
    pub fn set_unit(&mut self, unit: Unit) -> bool {
        std::mem::replace(&mut self.unit, unit) != unit
    }

    /// The text Enter or Ctrl+C copies: what is shown, once no drag holds it.
    pub fn copied_text(&self) -> Option<String> {
        let shown = self.shown.as_ref().filter(|_| self.drag.is_none())?;
        Some(copy_text(shown.measured.reading(), self.unit, shown.dpi))
    }

    /// The pixels what Enter or Ctrl+C copies spans across and down, on the
    /// screen it is on.
    pub fn measured_size(&self) -> Option<(u32, u32)> {
        let shown = self.shown.as_ref().filter(|_| self.drag.is_none())?;
        Some(shown.measured.extent())
    }

    /// The pointer aims at `at`: what follows it is worked out again, and
    /// drawn again only when it changed.
    fn aim<Pixels: AsRef<[u8]>>(&mut self, at: VirtualPoint, frames: &FrameSet<Pixels>) -> SpanAction {
        let guides_before = self.guides_at();
        self.pointer = Some(at);
        let mut changed = std::mem::replace(&mut self.clamped, false);
        if self.mode == Mode::Spacing {
            let shown = frames.frame_holding(at).and_then(|frame| {
                let spacing = spacing_at(frame, at)?;
                Some(Shown {
                    measured: Measured::Spacing { spacing, at },
                    screen: frame.bounds(),
                    dpi: frame.dpi(),
                    edges: Vec::new(),
                })
            });
            changed |= shown != self.shown;
            self.shown = shown;
        }
        changed |= self.guides_at() != guides_before;
        if changed { SpanAction::Redraw } else { SpanAction::Nothing }
    }

    fn click<Pixels: AsRef<[u8]>>(&mut self, at: VirtualPoint, shift: bool, frames: &FrameSet<Pixels>) -> SpanAction {
        if self.mode == Mode::Spacing {
            self.aim(at, frames);
        }
        match self.copied_text() {
            Some(text) => SpanAction::Copy { text, close: !shift },
            None => SpanAction::Nothing,
        }
    }

    /// A drag began at `from`: its first end, snapped as the keys allow.
    fn begin<Pixels: AsRef<[u8]>>(&mut self, from: VirtualPoint, modifiers: Modifiers, frames: &FrameSet<Pixels>) {
        self.shown = None;
        self.clamped = false;
        self.drag = frames.frame_holding(from).map(|frame| {
            let (screen, dpi) = (frame.bounds(), frame.dpi());
            let from = match self.snaps(modifiers) {
                true => snap_point(frame, screen, from, snap_reach(dpi)),
                false => SnappedPoint::free(from),
            };
            Drag { from, screen, dpi }
        });
    }

    /// The drag's other end is at `to`: measure to it.
    fn follow<Pixels: AsRef<[u8]>>(
        &mut self,
        to: VirtualPoint,
        modifiers: Modifiers,
        frames: &FrameSet<Pixels>,
    ) -> SpanAction {
        let Some(drag) = self.drag else {
            return SpanAction::Nothing;
        };
        let Some(frame) = frames.frame_holding(drag.from.point) else {
            return SpanAction::Nothing;
        };
        let reach = self.snaps(modifiers).then(|| snap_reach(drag.dpi));
        let dragged = drag_end(frame, drag.screen, to, reach);
        self.clamped = dragged.clamped;
        let (measured, edges) = match self.mode {
            Mode::Box => (Measured::Box(BoxMeasure::between(drag.from.point, dragged.end.point)), Vec::new()),
            _ => {
                let line = LineMeasure::new(drag.from, dragged.end, modifiers.shift, drag.screen);
                let edges = edges_of(frame, line.from).chain(edges_of(frame, line.to)).collect();
                (Measured::Line(line), edges)
            }
        };
        self.shown = Some(Shown { measured, screen: drag.screen, dpi: drag.dpi, edges });
        SpanAction::Redraw
    }

    /// Whether a drag's ends snap. Only Line and Box drags reach it: Spacing
    /// folds every drag into `aim` and has no end to pull.
    fn snaps(&self, modifiers: Modifiers) -> bool {
        effective_snapping(self.snapping, modifiers.control)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Mode, Modifiers, SpanAction, SpanTool};
    use crate::screen_tools::span::shown::Measured;
    use crate::screen_tools::session::frame_set::{Frame, FrameSet, VirtualRect};
    use crate::screen_tools::session::session_state::Intent;
    use crate::screen_tools::edges::{Axis, Run};
    use crate::screen_tools::span::units::Unit;
    use crate::screen_tools::test_support::{GREY, ORANGE, TEAL, painted, point, solid};

    const FREE: Modifiers = Modifiers { shift: false, control: false };
    const CONTROL: Modifiers = Modifiers { shift: false, control: true };

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    /// A 150 percent screen with two swatches of 300 x 120 pixels: orange
    /// from column 132, teal from column 456, rows 282 to 401.
    fn desk() -> FrameSet<Vec<u8>> {
        let shapes = [(area(132, 282, 432, 402), ORANGE), (area(456, 282, 756, 402), TEAL)];
        FrameSet::new(vec![painted((0, 0), (1200, 600), 144, GREY, &shapes)])
    }

    /// Press at `from`, drag through `to` and release there.
    fn drag(tool: &mut SpanTool, desk: &FrameSet<Vec<u8>>, from: (i32, i32), to: (i32, i32), keys: Modifiers) -> SpanAction {
        let (from, to) = (point(from.0, from.1), point(to.0, to.1));
        tool.on_intent(Intent::DragStarted { from, to }, keys, desk);
        tool.on_intent(Intent::DragEnded { from, to }, keys, desk)
    }

    fn copy(text: &str, close: bool) -> SpanAction {
        SpanAction::Copy { text: text.to_owned(), close }
    }

    #[test]
    fn spacing_follows_the_pointer_and_a_click_copies_the_pair_under_it() {
        let desk = desk();
        let mut tool = SpanTool::new(Mode::Spacing, Unit::ScreenPixels, true);
        assert_eq!(tool.on_intent(Intent::Aim { at: point(243, 340) }, FREE, &desk), SpanAction::Redraw);
        let shown = tool.shown().expect("spacing under the pointer");
        assert_eq!(shown.dpi, 144);
        assert!(matches!(shown.measured, Measured::Spacing { .. }));
        assert_eq!(tool.guides_at(), None, "Spacing draws arms, never guides");
        let click = Intent::Click { at: point(243, 340), shift: false };
        assert_eq!(tool.on_intent(click, FREE, &desk), copy("300 x 120", true));
        let stays = Intent::Click { at: point(300, 300), shift: true };
        assert_eq!(tool.on_intent(stays, FREE, &desk), copy("300 x 120", false), "Shift+click copies and stays");
        tool.set_unit(Unit::ScaledPixels);
        assert_eq!(tool.copied_text().as_deref(), Some("200 x 80"), "the copy follows the unit");
    }

    #[test]
    fn an_aim_that_changes_nothing_shown_asks_for_no_redraw() {
        let desk = desk();
        let aim = |x, y| Intent::Aim { at: point(x, y) };
        let mut spacing = SpanTool::new(Mode::Spacing, Unit::ScreenPixels, true);
        assert_eq!(spacing.on_intent(aim(243, 340), FREE, &desk), SpanAction::Redraw);
        assert_eq!(spacing.on_intent(aim(243, 340), FREE, &desk), SpanAction::Nothing, "the same pixel");
        assert_eq!(spacing.on_intent(aim(244, 340), FREE, &desk), SpanAction::Redraw, "the arms cross elsewhere");
        let mut line = SpanTool::new(Mode::Line, Unit::ScreenPixels, true);
        assert_eq!(line.on_intent(aim(10, 10), FREE, &desk), SpanAction::Redraw, "the guides move");
        assert_eq!(line.on_intent(aim(10, 10), FREE, &desk), SpanAction::Nothing);
        drag(&mut line, &desk, (136, 340), (428, 340), FREE);
        assert_eq!(line.on_intent(aim(20, 20), FREE, &desk), SpanAction::Nothing, "a held line stays as it is");
    }

    #[test]
    fn a_line_snaps_its_ends_to_the_edges_and_is_held_once_released() {
        let desk = desk();
        let mut tool = SpanTool::new(Mode::Line, Unit::ScreenPixels, true);
        assert_eq!(tool.on_intent(Intent::Aim { at: point(10, 10) }, FREE, &desk), SpanAction::Redraw);
        assert_eq!(tool.guides_at(), Some(point(10, 10)), "guides while it aims");
        assert_eq!(drag(&mut tool, &desk, (136, 340), (428, 340), FREE), SpanAction::Redraw);
        assert!(!tool.dragging());
        let Some(Measured::Line(line)) = tool.shown().map(|shown| shown.measured) else {
            panic!("a line is held");
        };
        assert_eq!((line.from.point, line.to.point), (point(132, 340), point(431, 340)), "both ends on the edges");
        let edges = &tool.shown().expect("held").edges;
        assert_eq!(edges.len(), 2, "one edge at each end");
        assert_eq!((edges[0].axis, edges[0].outside, edges[0].run), (Axis::Horizontal, 131, Run { start: 282, end: 401 }));
        assert_eq!(edges[1].outside, 432);
        assert_eq!(tool.guides_at(), None, "no guides over a held line");
        assert_eq!(tool.on_intent(Intent::Aim { at: point(700, 50) }, FREE, &desk), SpanAction::Nothing);
        let click = Intent::Click { at: point(700, 50), shift: false };
        assert_eq!(tool.on_intent(click, FREE, &desk), copy("300", true));
        tool.set_unit(Unit::ScaledPixels);
        assert_eq!(tool.copied_text().as_deref(), Some("200"));
    }

    #[test]
    fn ctrl_held_and_snapping_turned_off_leave_the_ends_free() {
        let desk = desk();
        let mut tool = SpanTool::new(Mode::Line, Unit::ScreenPixels, true);
        drag(&mut tool, &desk, (136, 340), (428, 340), CONTROL);
        assert_eq!(tool.copied_text().as_deref(), Some("293"), "Ctrl suspends snapping");
        assert!(tool.shown().expect("held").edges.is_empty());
        drag(&mut tool, &desk, (136, 340), (428, 340), FREE);
        assert_eq!(tool.copied_text().as_deref(), Some("300"), "snapping is back once Ctrl is up");
        assert!(!tool.toggle_snapping());
        assert!(!tool.snapping());
        drag(&mut tool, &desk, (136, 340), (428, 340), FREE);
        assert_eq!(tool.copied_text().as_deref(), Some("293"), "S turned it off");
        drag(&mut tool, &desk, (136, 340), (428, 340), CONTROL);
        assert_eq!(tool.copied_text().as_deref(), Some("300"), "with snapping off, Ctrl snaps once");
        assert!(!tool.snapping(), "Ctrl never changes the remembered mode");
        drag(&mut tool, &desk, (136, 340), (428, 340), FREE);
        assert_eq!(tool.copied_text().as_deref(), Some("293"), "free again once Ctrl is up");
        assert!(tool.toggle_snapping(), "the button turns it back on");
    }

    #[test]
    fn shift_keeps_a_line_level() {
        let desk = desk();
        let mut tool = SpanTool::new(Mode::Line, Unit::ScreenPixels, false);
        let shift = Modifiers { shift: true, control: false };
        drag(&mut tool, &desk, (600, 100), (700, 104), shift);
        let Some(Measured::Line(line)) = tool.shown().map(|shown| shown.measured) else {
            panic!("a line is held");
        };
        assert_eq!(line.to.point, point(700, 100));
        assert_eq!(tool.copied_text().as_deref(), Some("101"));
    }

    #[test]
    fn a_box_snaps_to_the_rectangle_it_is_dragged_round() {
        let desk = desk();
        let mut tool = SpanTool::new(Mode::Box, Unit::ScreenPixels, true);
        drag(&mut tool, &desk, (135, 285), (429, 399), FREE);
        assert_eq!(tool.copied_text().as_deref(), Some("300 x 120"));
        tool.set_unit(Unit::ScaledPixels);
        let click = Intent::Click { at: point(5, 5), shift: false };
        assert_eq!(tool.on_intent(click, FREE, &desk), copy("200 x 80", true));
    }

    #[test]
    fn a_dropped_drag_or_another_mode_clears_the_measurement() {
        let desk = desk();
        let mut tool = SpanTool::new(Mode::Box, Unit::ScreenPixels, true);
        drag(&mut tool, &desk, (135, 285), (429, 399), FREE);
        assert!(tool.shown().is_some());
        assert!(tool.set_mode(Mode::Line, &desk));
        assert!(tool.shown().is_none(), "a new mode starts empty");
        assert!(!tool.set_mode(Mode::Line, &desk), "the same mode changes nothing");
        let (from, to) = (point(136, 340), point(300, 340));
        tool.on_intent(Intent::DragStarted { from, to }, FREE, &desk);
        assert!(tool.copied_text().is_none(), "nothing copies while the drag holds it");
        assert_eq!(tool.on_intent(Intent::DragDropped, FREE, &desk), SpanAction::Redraw);
        assert!(tool.shown().is_none() && !tool.dragging(), "Esc dropped the drag");
        let click = Intent::Click { at: point(5, 5), shift: false };
        assert_eq!(tool.on_intent(click, FREE, &desk), SpanAction::Nothing, "a click with nothing held copies nothing");
        assert_eq!(tool.next_mode(), Mode::Box);
        tool.set_mode(Mode::Box, &desk);
        assert_eq!(tool.next_mode(), Mode::Spacing, "Tab comes round");
    }

    #[test]
    fn what_is_copied_has_its_size_in_screen_pixels_whatever_the_unit() {
        let desk = desk();
        let mut spacing = SpanTool::new(Mode::Spacing, Unit::ScaledPixels, true);
        assert_eq!(spacing.measured_size(), None, "nothing shown");
        spacing.on_intent(Intent::Aim { at: point(243, 340) }, FREE, &desk);
        assert_eq!(spacing.measured_size(), Some((300, 120)), "copied as 200 x 80, measured in pixels");
        let mut line = SpanTool::new(Mode::Line, Unit::ScreenPixels, true);
        drag(&mut line, &desk, (136, 340), (428, 340), FREE);
        assert_eq!(line.measured_size(), Some((300, 1)));
        let mut area = SpanTool::new(Mode::Box, Unit::ScreenPixels, true);
        let (from, to) = (point(135, 285), point(429, 399));
        area.on_intent(Intent::DragStarted { from, to }, FREE, &desk);
        assert_eq!(area.measured_size(), None, "held by the drag");
        area.on_intent(Intent::DragEnded { from, to }, FREE, &desk);
        assert_eq!(area.measured_size(), Some((300, 120)));
    }

    #[test]
    fn a_measurement_stops_at_the_edge_of_the_screen_it_began_on() {
        let left: Frame<Vec<u8>> = solid((0, 0), (300, 200), 96, GREY);
        let right: Frame<Vec<u8>> = solid((300, 0), (400, 200), 144, TEAL);
        let desk = FrameSet::new(vec![left, right]);
        let mut tool = SpanTool::new(Mode::Box, Unit::ScreenPixels, false);
        let (from, to) = (point(100, 50), point(450, 120));
        tool.on_intent(Intent::DragStarted { from, to }, FREE, &desk);
        assert!(tool.clamped(), "the end met the screen's edge");
        let shown = tool.shown().expect("a box");
        assert_eq!((shown.screen, shown.dpi), (area(0, 0, 300, 200), 96));
        assert_eq!(tool.on_intent(Intent::DragEnded { from, to }, FREE, &desk), SpanAction::Redraw);
        assert_eq!(tool.copied_text().as_deref(), Some("200 x 71"), "to the last pixel of the first screen");
        tool.on_intent(Intent::Aim { at: point(350, 20) }, FREE, &desk);
        assert!(!tool.clamped(), "the hint goes with the next move");
    }
}
