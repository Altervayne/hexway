//! Selecting marks and editing them with the pointer, with the Select tool
//! armed. A click takes the topmost mark under it (Shift adds or takes one
//! off), a drag from a mark moves the selection, a drag from a grip of a lone
//! selected mark resizes it, and a drag from empty canvas sweeps a marquee. A
//! drag changes nothing in the document while it lasts: the view shows the
//! marks as they would be, and the drag ends as one `Edit` for the window to
//! apply, one undo step. A mark a drawing tool just made is selected too, and
//! arming any tool but Select drops the selection.

// -- Crate Imports --
use super::EditorView;
use super::edit::{Edit, Pull, family_of};
use super::tools::thickness_width;
use crate::config::EditorTool;
use crate::render::LogicalPoint;
use crate::screen_tools::{Document, Handle, Hit, Mark, MarkId, Pixel, StillPoint, StillRect, handles, hit_at};

/// How far from a thin mark a click still takes it, and from a grip, in DIPs.
const BODY_SLACK: f32 = 6.0;
pub(super) const GRIP_SLACK: f32 = 8.0;
/// The least a marquee spans, in still pixels; less is a click on the canvas.
const MIN_MARQUEE: f32 = 2.0;
/// A side shorter than this many DIPs shows no grip at its middle.
const MIDDLE_GRIP_SPAN: f32 = 32.0;

/// The drag in progress, in still pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Drag {
    /// The selection follows the pointer from `from` by `by`. A press on one
    /// of several selected marks narrows to it if the pointer never moves.
    Move { from: StillPoint, by: (f32, f32), collapse: Option<MarkId> },
    /// A grip pulled: the pointer went down at `from` and is at `to`, and the
    /// grip follows it at the offset `grab` the press found it at.
    Resize { id: MarkId, handle: Handle, from: StillPoint, to: StillPoint, grab: (f32, f32), shift: bool },
    Marquee { from: StillPoint, to: StillPoint, shift: bool },
}

/// What the strip shows while a mark is selected: that mark's family, ink
/// and thickness (0 thin to 2 thick).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    pub family: EditorTool,
    pub ink: Pixel,
    pub place: usize,
}

/// The look of `mark` on a capture taken at `scale`, when it has one.
pub(super) fn look_of(mark: &Mark, scale: f32) -> Option<Look> {
    let family = family_of(mark)?;
    let gap = |place: usize| (thickness_width(family, place, scale) - mark.width).abs();
    let place = (0..3).min_by(|first, second| gap(*first).total_cmp(&gap(*second))).unwrap_or(1);
    Some(Look { family, ink: mark.ink, place })
}

impl EditorView {
    #[cfg(test)]
    pub fn selection(&self) -> &[MarkId] {
        &self.selection
    }

    /// `id` alone is selected, as a mark just drawn is.
    pub fn select_only(&mut self, id: MarkId) {
        self.selection = vec![id];
    }

    /// Whether a move, resize or marquee is going.
    pub fn holds_drag(&self) -> bool {
        self.drag.is_some()
    }

    /// `tool` is armed. Whether the view changed: any tool but Select drops
    /// the selection.
    pub fn arm(&mut self, tool: EditorTool) -> bool {
        let mut changed = std::mem::replace(&mut self.tool, tool) != tool;
        if tool != EditorTool::Select {
            changed |= !std::mem::take(&mut self.selection).is_empty();
            self.grip = None;
        }
        // An edit of the crop left behind is applied by whoever armed the tool.
        if tool != EditorTool::Crop {
            self.crop.drop_drag();
        }
        changed
    }

    /// Ctrl+A, with Select armed: every mark in the crop is selected. Whether
    /// that changed.
    pub fn select_all(&mut self, document: &Document) -> bool {
        let all: Vec<MarkId> = document.marks().iter().filter(|mark| self.in_crop(mark)).map(|mark| mark.id).collect();
        self.tool == EditorTool::Select && std::mem::replace(&mut self.selection, all.clone()) != all
    }

    /// Bring the view up to the document after it changed: marks that are
    /// gone leave the selection, the strip takes the look of the topmost
    /// selected mark, Undo and Redo name their steps, and the crop follows.
    pub fn follow(&mut self, document: &Document) {
        self.selection.retain(|id| document.mark(*id).is_some());
        let scale = self.capture_scale;
        self.look = self.selection.iter().rev().filter_map(|id| document.mark(*id)).find_map(|mark| look_of(mark, scale));
        (self.undo, self.redo) = (document.undo_label(), document.redo_label());
        self.follow_crop(document);
    }

    /// The selected mark's look, while one is selected.
    pub(super) fn shown_look(&self) -> Option<Look> {
        self.look.filter(|_| !self.selection.is_empty())
    }

    /// The still point under `at`, as the pointer sits on it.
    pub(super) fn exact_point(&self, at: LogicalPoint) -> StillPoint {
        let (x, y) = self.zoom.still_at(at);
        StillPoint { x, y }
    }

    /// `dips` of the window in still pixels at this zoom.
    pub(super) fn in_still(&self, dips: f32) -> f32 {
        dips / self.zoom.per_pixel()
    }

    /// Whether the grip of `mark` is drawn, and answers: a side too short
    /// to hold three grips keeps none at its middle.
    pub(super) fn grip_shown(&self, mark: &Mark, handle: Handle) -> bool {
        let frame = mark.frame();
        let side = match handle {
            Handle::Top | Handle::Bottom => frame.width(),
            Handle::Left | Handle::Right => frame.height(),
            _ => return true,
        };
        side * self.zoom.per_pixel() >= MIDDLE_GRIP_SPAN
    }

    /// What lies under `at`: a grip of the lone selected mark, with Select
    /// armed, else the topmost mark.
    pub(super) fn pick(&self, document: &Document, at: LogicalPoint) -> Option<Hit> {
        let exact = self.exact_point(at);
        let lone: &[MarkId] = if self.tool == EditorTool::Select { &self.selection } else { &[] };
        if let [lone] = lone {
            let marks = document.marks();
            let grabbed = hit_at(marks, &[*lone], exact, self.in_still(GRIP_SLACK));
            let shown = |hit: &Hit| match hit {
                Hit::Handle(id, handle) => document.mark(*id).is_some_and(|mark| self.grip_shown(mark, *handle)),
                Hit::Body(_) => false,
            };
            if grabbed.as_ref().is_some_and(shown) {
                return grabbed;
            }
        }
        hit_at(document.marks(), &[], exact, self.in_still(BODY_SLACK))
    }

    /// The pointer is at `at`: the grip under it lights. Whether that changed.
    pub fn hover_grip(&mut self, document: &Document, at: LogicalPoint) -> bool {
        if self.selection.len() != 1 || self.tool != EditorTool::Select {
            return self.grip.take().is_some();
        }
        let over = match self.pick(document, at) {
            Some(Hit::Handle(id, handle)) if self.over_canvas(at) && self.drag.is_none() => Some((id, handle)),
            _ => None,
        };
        std::mem::replace(&mut self.grip, over) != over
    }

    /// The pull of a grip the pointer is at `to` on, holding it where the
    /// press found it.
    fn pull(&self, (handle, to, grab): (Handle, StillPoint, (f32, f32)), shift: bool) -> Pull {
        let at = StillPoint { x: to.x + grab.0, y: to.y + grab.1 };
        Pull { handle, to: at, shift, limit: (self.still.0 as f32, self.still.1 as f32) }
    }

    /// A press at `at` with Select armed and no menu open, over the canvas:
    /// whether it began a selection or a drag.
    pub fn begin_select(&mut self, document: &Document, at: LogicalPoint, shift: bool) -> bool {
        let ready = self.tool == EditorTool::Select && !self.menu_open && !self.zoom_menu_open && self.over_canvas(at);
        if !ready {
            return false;
        }
        let (on, inside) = (self.still_point(at), self.zoom.still_rect().contains(at));
        // A grip's outer half lies off the still and still takes the press.
        match self.pick(document, at).filter(|found| inside || matches!(found, Hit::Handle(..))) {
            Some(Hit::Handle(id, handle)) => {
                let place = document.mark(id).and_then(|mark| handles(mark).into_iter().find(|(held, _)| *held == handle));
                let grab = place.map_or((0.0, 0.0), |(_, place)| (place.x - on.x, place.y - on.y));
                self.drag = Some(Drag::Resize { id, handle, from: on, to: on, grab, shift });
            }
            Some(Hit::Body(id)) if shift => match self.selection.iter().position(|held| *held == id) {
                Some(place) => {
                    self.selection.remove(place);
                }
                None => self.selection.push(id),
            },
            Some(Hit::Body(id)) => {
                let held = self.selection.contains(&id);
                if !held {
                    self.selection = vec![id];
                }
                self.drag = Some(Drag::Move { from: on, by: (0.0, 0.0), collapse: held.then_some(id) });
            }
            None => {
                if !shift {
                    self.selection.clear();
                }
                self.drag = inside.then_some(Drag::Marquee { from: on, to: on, shift });
            }
        }
        true
    }

    /// The pointer moved to `at` during a drag: whether what it shows changed.
    pub fn drag_select(&mut self, at: LogicalPoint, shift: bool) -> bool {
        let now = self.still_point(at);
        match self.drag.as_mut() {
            Some(Drag::Move { from, by, .. }) => {
                let next = (now.x - from.x, now.y - from.y);
                std::mem::replace(by, next) != next
            }
            Some(Drag::Resize { to, shift: held, .. } | Drag::Marquee { to, shift: held, .. }) => {
                let changed = *to != now || *held != shift;
                (*to, *held) = (now, shift);
                changed
            }
            None => false,
        }
    }

    /// Shift went down or up with the pointer still: whether a drag changed.
    pub(super) fn hold_drag_shift(&mut self, shift: bool) -> bool {
        match self.drag.as_mut() {
            Some(Drag::Resize { shift: held, .. } | Drag::Marquee { shift: held, .. }) => std::mem::replace(held, shift) != shift,
            _ => false,
        }
    }

    /// The drag ends at `at`: the edit it made, for the window to apply. A
    /// marquee only selects, and a move that went nowhere makes none.
    pub fn end_select(&mut self, document: &Document, at: LogicalPoint, shift: bool) -> Option<Edit> {
        self.drag_select(at, shift);
        match self.drag.take()? {
            Drag::Move { by: (0.0, 0.0), collapse, .. } => {
                if let Some(id) = collapse {
                    self.selection = vec![id];
                }
                None
            }
            Drag::Move { by, .. } => Some(Edit::Move { ids: self.selection.clone(), by }),
            Drag::Resize { from, to, .. } if from == to => None,
            Drag::Resize { id, handle, to, grab, shift, .. } => Some(Edit::Resize { id, pull: self.pull((handle, to, grab), shift) }),
            Drag::Marquee { from, to, shift } => {
                let area = StillRect::from_corners(from, to);
                if area.width().max(area.height()) >= MIN_MARQUEE {
                    let swept = document.marks().iter().filter(|mark| mark.bounds().meets(area)).map(|mark| mark.id);
                    if shift {
                        swept.for_each(|id| if !self.selection.contains(&id) { self.selection.push(id) });
                    } else {
                        self.selection = swept.collect();
                    }
                }
                None
            }
        }
    }

    /// The marks a drag, a gesture or the text box changes or makes, as they
    /// stand now: the canvas paints each over the document's own of the same
    /// id, and a new one, which has the id 0, over all.
    pub fn live_marks(&self, document: &Document) -> Vec<Mark> {
        let mut live: Vec<Mark> = match self.drag {
            Some(Drag::Move { by, .. }) if by != (0.0, 0.0) => {
                self.selection.iter().filter_map(|id| document.mark(*id)).map(|mark| mark.moved(by.0, by.1)).collect()
            }
            Some(Drag::Resize { from, to, .. }) if from == to => Vec::new(),
            Some(Drag::Resize { id, handle, to, grab, shift, .. }) => {
                let pull = self.pull((handle, to, grab), shift);
                document.mark(id).map(|mark| pull.of(mark)).into_iter().collect()
            }
            _ => Vec::new(),
        };
        live.extend(self.preview());
        live.extend(self.box_mark());
        live
    }

    /// The sweep a marquee drag is making, in still pixels.
    pub(super) fn marquee(&self) -> Option<StillRect> {
        match self.drag {
            Some(Drag::Marquee { from, to, .. }) => Some(StillRect::from_corners(from, to)),
            _ => None,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Drag;
    use crate::config::{EditorState, EditorTool};
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::screen_tools::{Document, EditLabel, Handle, MarkId, MarkKind, Pixel, StillPoint, StillRect};
    use crate::ui::snap_editor::edit::{Edit, Pull};
    use crate::ui::snap_editor::EditorView;

    const INK: Pixel = Pixel { red: 9, green: 8, blue: 7 };

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> StillRect {
        StillRect { left, top, right, bottom }
    }

    /// A Select view of a 400 x 300 still at 100 percent, its middle (200, 150)
    /// under (526.5, 346.5).
    fn view() -> EditorView {
        let mut view = EditorView::restored(&EditorState::default(), (400, 300), 96, true);
        view.zoom.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 });
        view
    }

    /// The window's point over the still point (`x`, `y`).
    fn at(x: f32, y: f32) -> LogicalPoint {
        LogicalPoint { x: 526.5 + x - 200.0, y: 346.5 + y - 150.0 }
    }

    /// Two boxes side by side over a third, then a thin arrow.
    fn document() -> (Document, [MarkId; 3]) {
        let mut document = Document::new(400, 300).expect("a document");
        let solid = document.add(MarkKind::Solid { bounds: rect(20.0, 20.0, 120.0, 90.0) }, INK, 1.0).expect("solid");
        let boxed = document.add(MarkKind::Rectangle { bounds: rect(60.0, 60.0, 200.0, 140.0) }, INK, 4.0).expect("rectangle");
        let arrow = document.add(MarkKind::Arrow { from: point(250.0, 200.0), to: point(350.0, 200.0), line: false }, INK, 4.0).expect("arrow");
        (document, [solid, boxed, arrow])
    }

    fn point(x: f32, y: f32) -> StillPoint {
        StillPoint { x, y }
    }

    fn click(view: &mut EditorView, document: &Document, (x, y): (f32, f32), shift: bool) {
        view.begin_select(document, at(x, y), shift);
        view.end_select(document, at(x, y), shift);
    }

    #[test]
    fn a_click_takes_the_topmost_mark_and_empty_canvas_takes_none() {
        let (document, [solid, boxed, _]) = document();
        let mut view = view();
        click(&mut view, &document, (80.0, 80.0), false);
        assert_eq!(view.selection(), [solid], "the solid block lies under the rectangle's hollow");
        click(&mut view, &document, (60.5, 100.0), false);
        assert_eq!(view.selection(), [boxed], "the rectangle's edge, above the solid");
        click(&mut view, &document, (300.0, 40.0), false);
        assert!(view.selection().is_empty(), "empty canvas clears");
        assert!(!view.holds_drag(), "a click is no drag");
    }

    #[test]
    fn shift_adds_a_mark_and_takes_one_off_and_a_press_in_the_margin_or_with_another_tool_selects_nothing() {
        let (document, [solid, _, arrow]) = document();
        let mut view = view();
        click(&mut view, &document, (80.0, 80.0), false);
        click(&mut view, &document, (300.0, 200.0), true);
        assert_eq!(view.selection(), [solid, arrow]);
        click(&mut view, &document, (80.0, 80.0), true);
        assert_eq!(view.selection(), [arrow], "Shift on a selected mark takes it off");
        view.arm(EditorTool::Pen);
        assert!(view.selection().is_empty(), "a drawing tool drops the selection");
        assert!(!view.begin_select(&document, at(80.0, 80.0), false), "only Select selects");
        view.arm(EditorTool::Select);
        view.begin_select(&document, at(-100.0, 150.0), false);
        assert!(!view.holds_drag(), "the grey margin round the still starts no sweep");
    }

    #[test]
    fn a_marquee_selects_what_it_touches_and_shift_adds_and_a_tiny_one_is_a_click() {
        let (document, [solid, boxed, arrow]) = document();
        let mut view = view();
        view.begin_select(&document, at(10.0, 10.0), false);
        assert_eq!(view.marquee(), Some(rect(10.0, 10.0, 10.0, 10.0)));
        view.drag_select(at(80.0, 70.0), false);
        assert_eq!(view.marquee(), Some(rect(10.0, 10.0, 80.0, 70.0)));
        assert!(view.end_select(&document, at(80.0, 70.0), false).is_none(), "a sweep only selects");
        assert_eq!(view.selection(), [solid, boxed], "both are touched, the arrow is not");
        view.begin_select(&document, at(240.0, 190.0), true);
        view.end_select(&document, at(360.0, 210.0), true);
        assert_eq!(view.selection(), [solid, boxed, arrow]);
        view.begin_select(&document, at(380.0, 280.0), false);
        view.end_select(&document, at(380.5, 280.5), false);
        assert!(view.selection().is_empty(), "under two pixels is a click on empty canvas");
    }

    #[test]
    fn a_drag_from_a_mark_moves_the_selection_whole_pixels_in_one_edit_and_shows_it_moved_meanwhile() {
        let (mut document, [solid, boxed, _]) = document();
        let mut view = view();
        view.begin_select(&document, at(80.0, 80.0), false);
        assert!(matches!(view.drag, Some(Drag::Move { .. })));
        assert!(view.drag_select(at(85.4, 84.6), false));
        let live = view.live_marks(&document);
        assert_eq!((live.len(), live[0].id, live[0].frame()), (1, solid, rect(25.0, 25.0, 125.0, 95.0)), "the pointer is rounded to whole pixels");
        let edit = view.end_select(&document, at(85.4, 84.6), false).expect("a move");
        assert_eq!(edit, Edit::Move { ids: vec![solid], by: (5.0, 5.0) });
        edit.apply(&mut document).expect("applied");
        assert_eq!(document.undo_label(), Some(EditLabel::Moved));
        assert_eq!(document.mark(boxed).expect("kept").frame(), rect(60.0, 60.0, 200.0, 140.0));
        assert!(view.live_marks(&document).is_empty());
    }

    #[test]
    fn a_press_on_one_of_several_selected_marks_moves_them_all_and_a_click_narrows_to_it() {
        let (document, [solid, boxed, _]) = document();
        let mut view = view();
        view.selection = vec![solid, boxed];
        view.begin_select(&document, at(100.0, 70.0), false);
        let edit = view.end_select(&document, at(110.0, 70.0), false).expect("a move");
        assert_eq!(edit, Edit::Move { ids: vec![solid, boxed], by: (10.0, 0.0) });
        view.selection = vec![solid, boxed];
        view.begin_select(&document, at(60.5, 100.0), false);
        assert!(view.end_select(&document, at(60.5, 100.0), false).is_none());
        assert_eq!(view.selection(), [boxed], "no movement: the click narrows the selection to that mark");
    }

    #[test]
    fn a_grip_of_a_lone_selected_mark_resizes_it_and_shift_is_kept_in_the_edit() {
        let (mut document, [_, boxed, _]) = document();
        let mut view = view();
        view.select_only(boxed);
        view.begin_select(&document, at(200.0, 140.0), false);
        assert!(matches!(view.drag, Some(Drag::Resize { handle: Handle::BottomRight, .. })));
        assert!(view.hold_drag_shift(true) && !view.hold_drag_shift(true));
        view.drag_select(at(340.0, 160.0), true);
        let live = view.live_marks(&document);
        assert_eq!(live[0].frame(), rect(60.0, 60.0, 340.0, 220.0), "proportions kept: 140 x 80 grows to 280 x 160");
        let edit = view.end_select(&document, at(340.0, 160.0), true).expect("a resize");
        assert!(matches!(edit, Edit::Resize { id, pull: Pull { handle: Handle::BottomRight, shift: true, .. } } if id == boxed));
        edit.apply(&mut document).expect("applied");
        assert_eq!(document.undo_label(), Some(EditLabel::Resized));
    }

    #[test]
    fn a_click_on_a_grip_makes_no_edit_and_a_pull_keeps_the_offset_the_press_found_it_at() {
        let (document, [_, boxed, _]) = document();
        let mut view = view();
        view.select_only(boxed);
        view.begin_select(&document, at(202.0, 141.0), false);
        assert!(view.live_marks(&document).is_empty(), "no pull yet: nothing to preview");
        assert!(view.end_select(&document, at(202.0, 141.0), false).is_none(), "a click: no step");
        view.begin_select(&document, at(202.0, 141.0), false);
        view.drag_select(at(212.0, 141.0), false);
        let live = view.live_marks(&document);
        assert_eq!(live[0].frame(), rect(60.0, 60.0, 210.0, 140.0), "the edge moved by the pointer's 10, not to the pointer");
    }

    #[test]
    fn a_grip_half_off_the_still_still_takes_the_press_and_grips_answer_only_with_select_armed() {
        let mut document = Document::new(400, 300).expect("a document");
        let id = document.add(MarkKind::Rectangle { bounds: rect(300.0, 100.0, 400.0, 150.0) }, INK, 4.0).expect("rectangle");
        let mut view = view();
        view.select_only(id);
        view.begin_select(&document, at(402.0, 152.0), false);
        assert!(matches!(view.drag, Some(Drag::Resize { handle: Handle::BottomRight, .. })), "the grip's outer half lies off the still");
        view.end_select(&document, at(402.0, 152.0), false);
        assert!(view.hover_grip(&document, at(400.0, 150.0)));
        view.tool = EditorTool::Pen;
        assert!(view.chrome(&document, &[]).grips.is_empty() && !view.chrome(&document, &[]).frames.is_empty(), "the frame, no grips");
        assert!(view.hover_grip(&document, at(400.0, 150.0)), "the lit grip goes when the tool is not Select");
        assert!(view.grip.is_none());
        view.tool = EditorTool::Select;
        view.selection.push(MarkId(77));
        assert!(!view.hover_grip(&document, at(400.0, 150.0)) && view.grip.is_none(), "two selected: no grips to light");
    }

    #[test]
    fn grips_are_two_for_an_arrow_eight_for_a_box_four_for_a_small_one_and_none_for_the_rest() {
        let mut document = Document::new(400, 300).expect("a document");
        let big = document.add(MarkKind::Rectangle { bounds: rect(10.0, 10.0, 110.0, 70.0) }, INK, 4.0).expect("big");
        let small = document.add(MarkKind::Ellipse { bounds: rect(150.0, 10.0, 170.0, 28.0) }, INK, 4.0).expect("small");
        let arrow = document.add(MarkKind::Arrow { from: point(10.0, 100.0), to: point(90.0, 100.0), line: true }, INK, 3.0).expect("arrow");
        let pen = document.add(MarkKind::Pen { points: vec![point(10.0, 150.0), point(60.0, 190.0)] }, INK, 3.0).expect("pen");
        let step = document.add(MarkKind::Step { centre: point(200.0, 200.0) }, INK, 14.0).expect("step");
        let mut view = view();
        let grips = |view: &mut EditorView, ids: &[MarkId]| {
            view.selection = ids.to_vec();
            view.chrome(&document, &view.live_marks(&document)).grips.len()
        };
        assert_eq!(
            [big, small, arrow, pen, step].map(|id| grips(&mut view, &[id])),
            [8, 4, 2, 0, 0],
            "a 20 by 18 box is under 32 across: its sides keep no middle grip"
        );
        assert_eq!(grips(&mut view, &[big, small]), 0, "several selected: no grips");
        assert_eq!(grips(&mut view, &[]), 0);
    }

    #[test]
    fn escape_ends_a_drag_before_the_selection_and_the_selection_before_the_window() {
        let (document, [solid, ..]) = document();
        let mut view = view();
        view.begin_select(&document, at(80.0, 80.0), false);
        assert!(view.escape() && !view.holds_drag());
        assert_eq!(view.selection(), [solid], "the drag first");
        assert!(view.escape() && view.selection().is_empty(), "then the selection");
        assert!(!view.escape(), "then the window's own close");
        view.select_only(solid);
        view.menu_open = true;
        assert!(view.escape() && !view.menu_open && view.selection() == [solid], "a menu closes before the selection goes");
    }

    #[test]
    fn select_all_needs_select_and_following_the_document_drops_marks_that_are_gone_and_names_the_steps() {
        let (mut document, [solid, boxed, arrow]) = document();
        let mut view = view();
        assert!(view.select_all(&document) && !view.select_all(&document));
        assert_eq!(view.selection(), [solid, boxed, arrow]);
        view.arm(EditorTool::Pen);
        assert!(!view.select_all(&document), "Pen is armed");
        assert!(view.selection().is_empty());
        view.tool = EditorTool::Select;
        view.select_all(&document);
        Edit::Delete(vec![boxed]).apply(&mut document).expect("deleted");
        view.follow(&document);
        assert_eq!(view.selection(), [solid, arrow]);
        assert_eq!((view.undo, view.redo), (Some(EditLabel::Deleted), None));
        document.undo();
        view.follow(&document);
        assert_eq!((view.undo, view.redo), (Some(EditLabel::Added(crate::screen_tools::MarkTag::Arrow)), Some(EditLabel::Deleted)));
    }

    #[test]
    fn the_strip_takes_the_look_of_the_topmost_selected_mark_with_its_nearest_thickness() {
        let mut document = Document::new(400, 300).expect("a document");
        let thick = document.add(MarkKind::Rectangle { bounds: rect(10.0, 10.0, 90.0, 60.0) }, Pixel { red: 200, green: 0, blue: 0 }, 12.0).expect("rectangle");
        let hidden = document.add(MarkKind::Solid { bounds: rect(100.0, 10.0, 190.0, 60.0) }, INK, 1.0).expect("solid");
        let mut view = EditorView::restored(&EditorState::default(), (400, 300), 144, true);
        view.selection = vec![thick, hidden];
        view.follow(&document);
        let look = view.shown_look().expect("the rectangle has one, the hidden block none");
        assert_eq!((look.family, look.ink.red, look.place), (EditorTool::Rectangle, 200, 2), "12 still pixels is 8 DIPs at 150 percent: thick");
        view.selection = vec![hidden];
        view.follow(&document);
        assert!(view.shown_look().is_none());
    }
}
