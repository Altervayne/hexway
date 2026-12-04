//! What an edit of the selection does to the document, each one undo step: a
//! move, a resize by one grip, a text's new width, a delete, or a new ink or
//! thickness. An edit is plain data, so the preview a drag shows and the mark
//! the document keeps at its end come out of the one routine and cannot
//! differ. The view makes edits, adds a mark a drag made and walks the undo in
//! the document the window holds, and follows it after each.

// -- Crate Imports --
use super::EditorView;
use super::gesture::snap_angle;
use super::keys::{EditorKey, KeyEffect};
use super::paint_cache::text_inset;
use super::target::EditorOutcome;
use super::text_wrap::MIN_WRAP_SIZES;
use super::tools::{NewMark, thickness_width};
use crate::config::EditorTool;
use crate::render::{MeasureContext, SizedText};
use crate::screen_tools::{Document, EditLabel, Handle, Mark, MarkId, MarkKind, Pixel, Refusal, StillPoint, StillRect, TimeSpan, dragged};

/// The least a box pulled by a grip keeps on a side, in still pixels.
const MIN_SIDE: f32 = 4.0;

/// A grip pulled to a point: the resize a drag makes, with Shift held or
/// not, on a still of `limit` pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    pub handle: Handle,
    pub to: StillPoint,
    pub shift: bool,
    pub limit: (f32, f32),
}

/// One change to the document.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// The marks moved by (x, y) still pixels.
    Move { ids: Vec<MarkId>, by: (f32, f32) },
    /// One mark resized by a grip.
    Resize { id: MarkId, pull: Pull },
    Delete(Vec<MarkId>),
    /// An ink, a thickness place (0 thin to 2 thick), or both, for a capture
    /// taken at `scale`; a text mark takes the bounds and wrap width in
    /// `fits`, measured at its new size.
    Restyle { ids: Vec<MarkId>, ink: Option<Pixel>, place: Option<usize>, scale: f32, fits: Vec<TextFit> },
    /// A text mark's lines wrapped at `wrap` still pixels, or not wrapped, in
    /// `bounds`.
    Wrap { id: MarkId, bounds: StillRect, wrap: Option<f32> },
    /// A mark of a recording shown during `span` instead.
    Span { id: MarkId, span: TimeSpan },
}

/// A text mark measured anew: its bounds and the width its lines wrap at.
pub(super) type TextFit = (MarkId, StillRect, Option<f32>);

impl Edit {
    /// Make the change as one undo step; one that changes nothing makes none.
    pub fn apply(&self, document: &mut Document) -> Result<(), Refusal> {
        match self {
            Edit::Move { ids, by } => document.update(ids, EditLabel::Moved, |mark| mark.moved(by.0, by.1)),
            Edit::Resize { id, pull } => document.update(&[*id], EditLabel::Resized, |mark| pull.of(mark)),
            Edit::Delete(ids) => document.remove(ids),
            Edit::Restyle { ids, ink, place, scale, fits } => {
                document.update(ids, EditLabel::Restyled, |mark| restyled(mark, (*ink, *place), (*scale, fits)))
            }
            Edit::Wrap { id, bounds, wrap } => document.update(&[*id], EditLabel::Resized, |mark| wrapped(mark, *bounds, *wrap)),
            Edit::Span { id, span } => document.update(&[*id], EditLabel::Resized, |mark| Mark { span: Some(*span), ..mark.clone() }),
        }
    }
}

/// The text mark `mark` with its text at `size`, on a capture taken at
/// `scale`, measured anew with its top-left kept. While `wraps`, its lines
/// wrap as they did, at no less than `MIN_WRAP_SIZES` sizes; else they no
/// longer wrap.
pub(super) fn text_fit(mark: &Mark, (size, wraps): (f32, bool), scale: f32, measure: &MeasureContext<'_>) -> Option<TextFit> {
    let MarkKind::Text { bounds, text, plate, wrap } = &mark.kind else {
        return None;
    };
    let wrap = wrap.filter(|_| wraps).map(|wrap| wrap.max(MIN_WRAP_SIZES * size));
    let extent = measure.sized_extent(SizedText { text, size, semibold: true, wrap });
    let (across, down) = text_inset(scale, *plate);
    let (right, bottom) = (bounds.left + extent.width + 2.0 * across, bounds.top + extent.height + 2.0 * down);
    Some((mark.id, StillRect { right, bottom, ..*bounds }, wrap))
}

/// The text mark `mark` wrapped at `wrap`, or not, in `bounds`; any other
/// mark as it is.
pub(super) fn wrapped(mark: &Mark, bounds: StillRect, wrap: Option<f32>) -> Mark {
    match &mark.kind {
        MarkKind::Text { text, plate, .. } => {
            Mark { kind: MarkKind::Text { bounds, text: text.clone(), plate: *plate, wrap }, ..mark.clone() }
        }
        _ => mark.clone(),
    }
}

impl EditorView {
    /// Make `edit` in `document`, one undo step. One the document refuses
    /// leaves it as it was, and the status bar says why when it is a cap.
    pub fn make_edit(&mut self, document: &mut Document, edit: &Edit) {
        self.pause_for_edit();
        if let Err(refusal) = edit.apply(document) {
            self.refused(refusal);
        }
        self.follow(document);
    }

    /// Add the mark a drag made, over the others, and select it.
    pub fn add_mark(&mut self, document: &mut Document, mark: NewMark) {
        self.nudged = None;
        self.pause_for_edit();
        match document.add_with_span(mark.kind, mark.ink, mark.width, self.new_span(document)) {
            Ok(id) => self.select_only(id),
            Err(refusal) => {
                self.refused(refusal);
            }
        }
        self.follow(document);
    }

    /// The edit that gives the selection an ink, a thickness place, or both,
    /// its text marks measured by `measure` at their new size; none when
    /// nothing is selected.
    pub fn restyle(&self, document: &Document, (ink, place): (Option<Pixel>, Option<usize>), measure: &MeasureContext<'_>) -> Option<Edit> {
        if self.selection.is_empty() {
            return None;
        }
        let (ids, scale) = (self.selection.clone(), self.capture_scale);
        let size = place.map(|place| thickness_width(EditorTool::Text, place, scale));
        let marks = self.selection.iter().filter_map(|id| document.mark(*id));
        let fits = size.map(|size| marks.filter_map(|mark| text_fit(mark, (size, true), scale, measure)).collect()).unwrap_or_default();
        Some(Edit::Restyle { ids, ink, place, scale, fits })
    }

    /// Act on what a click or a key asked of the window, as far as the
    /// document goes: walk the undo, restyle the selection, measuring its
    /// text with `measure`, or apply or cancel the crop. Whether the document
    /// changed.
    pub fn act(&mut self, document: &mut Document, measure: &MeasureContext<'_>, outcome: EditorOutcome) -> bool {
        if outcome != EditorOutcome::Nothing {
            self.nudged = None;
        }
        // An output reads the document: a crop being edited is applied first.
        let output = matches!(outcome, EditorOutcome::Copy | EditorOutcome::SaveAs | EditorOutcome::Done(_));
        let applied = output && self.crop.has_draft() && self.apply_crop(document);
        let edit = match outcome {
            EditorOutcome::Transport(part) => return self.transport(part, document),
            EditorOutcome::Undo | EditorOutcome::Redo => {
                self.pause_for_edit();
                let moved = if outcome == EditorOutcome::Undo { document.undo() } else { document.redo() };
                self.follow(document);
                return moved;
            }
            EditorOutcome::Apply => {
                self.pause_for_edit();
                return self.apply_crop(document);
            }
            EditorOutcome::Cancel => {
                self.leave_crop();
                return false;
            }
            EditorOutcome::Ink(ink) => {
                self.fold_popup_restyle(document);
                self.restyle(document, (Some(ink), None), measure)
            }
            EditorOutcome::Thickness(place) => self.restyle(document, (None, Some(place)), measure),
            _ => None,
        };
        applied | edit.inspect(|edit| self.make_edit(document, edit)).is_some()
    }

    /// A key pressed: its edit made and its outcome acted on. Whether the
    /// editor draws again.
    pub fn press_key(&mut self, document: &mut Document, measure: &MeasureContext<'_>, key: EditorKey) -> bool {
        let KeyEffect { redraw, edit, amend, outcome } = self.key(key, document);
        if amend {
            document.undo();
        }
        let edited = edit.inspect(|edit| self.make_edit(document, edit)).is_some();
        redraw | edited | self.act(document, measure, outcome)
    }
}

/// The tool whose ink and thickness `mark` wears: none for a hidden region,
/// which has no ink to choose.
pub fn family_of(mark: &Mark) -> Option<EditorTool> {
    Some(match mark.kind {
        MarkKind::Pen { .. } => EditorTool::Pen,
        MarkKind::Highlighter { .. } => EditorTool::Highlighter,
        MarkKind::Arrow { .. } => EditorTool::Arrow,
        MarkKind::Rectangle { .. } => EditorTool::Rectangle,
        MarkKind::Ellipse { .. } => EditorTool::Ellipse,
        MarkKind::Step { .. } => EditorTool::Step,
        MarkKind::Text { .. } => EditorTool::Text,
        MarkKind::Solid { .. } | MarkKind::Mosaic { .. } => return None,
    })
}

/// `mark` in a new ink or thickness; a text mark takes its bounds and wrap
/// width from `fits` when its size changed.
fn restyled(mark: &Mark, (ink, place): (Option<Pixel>, Option<usize>), (scale, fits): (f32, &[TextFit])) -> Mark {
    let Some(family) = family_of(mark) else {
        return mark.clone();
    };
    let width = place.map_or(mark.width, |place| thickness_width(family, place, scale));
    let kind = match (&mark.kind, fits.iter().find(|(id, ..)| *id == mark.id)) {
        (MarkKind::Text { text, plate, .. }, Some((_, bounds, wrap))) if place.is_some() => {
            MarkKind::Text { bounds: *bounds, text: text.clone(), plate: *plate, wrap: *wrap }
        }
        (kind, _) => kind.clone(),
    };
    Mark { ink: ink.unwrap_or(mark.ink), width, kind, ..mark.clone() }
}

impl Pull {
    /// `mark` with the grip pulled. Shift keeps a box's proportions and swings
    /// an arrow's end onto a 45 degree step about the other end.
    pub fn of(&self, mark: &Mark) -> Mark {
        if let MarkKind::Arrow { from, to, .. } = &mark.kind {
            let anchor = if self.handle == Handle::Start { *to } else { *from };
            let end = if self.shift { snap_angle(anchor, self.to, self.limit) } else { self.to };
            return dragged(mark, self.handle, end);
        }
        let to = kept_open(mark.frame(), self.handle, self.to);
        match proportional(mark.frame(), self.handle, to).filter(|_| self.shift) {
            Some(frame) => mark.fitted(frame),
            None => dragged(mark, self.handle, to),
        }
    }
}

/// `to` held so a box pulled by `handle` keeps `MIN_SIDE` between the grip's
/// side and the opposite one: it never shrinks to nothing or flips over.
fn kept_open(frame: StillRect, handle: Handle, to: StillPoint) -> StillPoint {
    let x = match handle {
        Handle::TopLeft | Handle::Left | Handle::BottomLeft => to.x.min(frame.right - MIN_SIDE),
        Handle::TopRight | Handle::Right | Handle::BottomRight => to.x.max(frame.left + MIN_SIDE),
        _ => to.x,
    };
    let y = match handle {
        Handle::TopLeft | Handle::Top | Handle::TopRight => to.y.min(frame.bottom - MIN_SIDE),
        Handle::BottomLeft | Handle::Bottom | Handle::BottomRight => to.y.max(frame.top + MIN_SIDE),
        _ => to.y,
    };
    StillPoint { x, y }
}

/// The frame with `handle` pulled to `to` and its width to height ratio kept:
/// the opposite side or corner stays, and a pull past it flips the frame. A
/// frame with no area, or a handle that is not a box's, has none.
fn proportional(frame: StillRect, handle: Handle, to: StillPoint) -> Option<StillRect> {
    let (width, height) = (frame.width(), frame.height());
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    // The edge each axis pivots on, when the handle moves that axis.
    let pivot_x = match handle {
        Handle::TopLeft | Handle::Left | Handle::BottomLeft => Some(frame.right),
        Handle::TopRight | Handle::Right | Handle::BottomRight => Some(frame.left),
        _ => None,
    };
    let pivot_y = match handle {
        Handle::TopLeft | Handle::Top | Handle::TopRight => Some(frame.bottom),
        Handle::BottomLeft | Handle::Bottom | Handle::BottomRight => Some(frame.top),
        _ => None,
    };
    let along = |pivot: Option<f32>, at: f32, size: f32| pivot.map(|pivot| (at - pivot).abs() / size);
    let scale = match (along(pivot_x, to.x, width), along(pivot_y, to.y, height)) {
        (Some(across), Some(down)) => across.max(down),
        (Some(only), None) | (None, Some(only)) => only,
        (None, None) => return None,
    };
    let reach = |pivot: Option<f32>, at: f32, (middle, size): (f32, f32)| match pivot {
        Some(pivot) => (pivot, pivot + if at < pivot { -size } else { size }),
        None => (middle - size / 2.0, middle + size / 2.0),
    };
    let x = reach(pivot_x, to.x, ((frame.left + frame.right) / 2.0, width * scale));
    let y = reach(pivot_y, to.y, ((frame.top + frame.bottom) / 2.0, height * scale));
    Some(StillRect::from_corners(StillPoint { x: x.0, y: y.0 }, StillPoint { x: x.1, y: y.1 }))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Edit, NewMark, Pull, family_of, proportional};
    use crate::config::{EditorState, EditorTool};
    use crate::render::{RenderDevice, SizedText};
    use crate::screen_tools::{Document, EditLabel, Handle, Mark, MarkId, MarkKind, MarkTag, Pixel, Refusal, StillPoint, StillRect};
    use crate::ui::snap_editor::{EditorKey, EditorOutcome, EditorView};

    const INK: Pixel = Pixel { red: 1, green: 2, blue: 3 };
    const RED: Pixel = Pixel { red: 200, green: 0, blue: 0 };

    fn point(x: f32, y: f32) -> StillPoint {
        StillPoint { x, y }
    }

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> StillRect {
        StillRect { left, top, right, bottom }
    }

    fn pull(handle: Handle, to: StillPoint, shift: bool) -> Pull {
        Pull { handle, to, shift, limit: (1000.0, 1000.0) }
    }

    fn document() -> (Document, MarkId, MarkId) {
        let mut document = Document::new(400, 300).expect("a document");
        let boxed = document.add(MarkKind::Rectangle { bounds: rect(100.0, 100.0, 200.0, 150.0) }, INK, 4.0).expect("a rectangle");
        let arrow = document.add(MarkKind::Arrow { from: point(10.0, 10.0), to: point(110.0, 10.0), line: false }, INK, 4.0).expect("an arrow");
        (document, boxed, arrow)
    }

    #[test]
    fn a_move_is_one_step_named_move_and_undo_and_redo_give_the_same_marks_back() {
        let (mut document, boxed, arrow) = document();
        let before = std::sync::Arc::clone(document.marks());
        Edit::Move { ids: vec![boxed, arrow], by: (5.0, -3.0) }.apply(&mut document).expect("moved");
        assert_eq!(document.undo_label(), Some(EditLabel::Moved));
        assert_eq!(document.mark(boxed).expect("kept").frame(), rect(105.0, 97.0, 205.0, 147.0));
        assert!(document.undo());
        assert!(std::sync::Arc::ptr_eq(&before, document.marks()), "undo is the very list from before");
        assert!(document.redo());
        assert_eq!(document.mark(arrow).expect("kept").frame().left, 15.0);
    }

    #[test]
    fn a_resize_pulls_one_edge_and_shift_keeps_the_proportions_from_the_opposite_corner() {
        let (mut document, boxed, _) = document();
        Edit::Resize { id: boxed, pull: pull(Handle::Right, point(300.0, 999.0), false) }.apply(&mut document).expect("resized");
        assert_eq!(document.mark(boxed).expect("kept").frame(), rect(100.0, 100.0, 300.0, 150.0));
        assert_eq!(document.undo_label(), Some(EditLabel::Resized));
        document.undo();
        let kept = pull(Handle::BottomRight, point(300.0, 150.0), true).of(document.mark(boxed).expect("kept"));
        assert_eq!(kept.frame(), rect(100.0, 100.0, 300.0, 200.0), "2 : 1 stays: 200 wide, 100 high");
        let taller = pull(Handle::TopLeft, point(0.0, 100.0), true).of(document.mark(boxed).expect("kept"));
        assert_eq!(taller.frame(), rect(0.0, 50.0, 200.0, 150.0), "the pull is wider than tall: width leads, the corner stays");
    }

    #[test]
    fn a_box_keeps_four_pixels_a_side_and_a_pull_past_the_opposite_edge_stops_there() {
        let (document, boxed, _) = document();
        let mark = document.mark(boxed).expect("kept");
        let past = pull(Handle::Right, point(20.0, 0.0), false).of(mark);
        assert_eq!(past.frame(), rect(100.0, 100.0, 104.0, 150.0), "no flip, no collapse");
        let corner = pull(Handle::TopLeft, point(500.0, 500.0), false).of(mark);
        assert_eq!(corner.frame(), rect(196.0, 146.0, 200.0, 150.0));
        let square = pull(Handle::BottomRight, point(0.0, 0.0), true).of(mark);
        assert!(square.frame().width() >= 4.0 && square.frame().height() >= 2.0 && square.frame().left == 100.0, "kept proportions from the held corner");
    }

    #[test]
    fn a_pull_past_the_opposite_side_flips_the_box_and_an_edge_pull_scales_about_the_middle() {
        let frame = rect(100.0, 100.0, 200.0, 150.0);
        assert_eq!(proportional(frame, Handle::BottomRight, point(0.0, 50.0)), Some(rect(0.0, 50.0, 100.0, 100.0)));
        assert_eq!(proportional(frame, Handle::Right, point(300.0, 0.0)), Some(rect(100.0, 75.0, 300.0, 175.0)), "taller about its middle");
        assert_eq!(proportional(rect(0.0, 0.0, 10.0, 0.0), Handle::Right, point(20.0, 0.0)), None, "no height to keep");
        assert_eq!(proportional(frame, Handle::End, point(0.0, 0.0)), None);
    }

    #[test]
    fn shift_swings_an_arrow_end_onto_a_45_degree_step_about_the_other_end() {
        let (document, _, arrow) = document();
        let mark = document.mark(arrow).expect("kept");
        let flat = pull(Handle::End, point(160.0, 14.0), true).of(mark);
        assert_eq!(flat.kind, MarkKind::Arrow { from: point(10.0, 10.0), to: point(10.0 + 150.0_f32.hypot(4.0), 10.0), line: false });
        let free = pull(Handle::Start, point(30.0, 40.0), false).of(mark);
        assert_eq!(free.kind, MarkKind::Arrow { from: point(30.0, 40.0), to: point(110.0, 10.0), line: false });
    }

    #[test]
    fn a_delete_is_one_step_named_delete_and_undo_brings_the_marks_back() {
        let (mut document, boxed, arrow) = document();
        Edit::Delete(vec![boxed, arrow]).apply(&mut document).expect("deleted");
        assert!(document.marks().is_empty());
        assert_eq!(document.undo_label(), Some(EditLabel::Deleted));
        document.undo();
        assert_eq!(document.marks().len(), 2);
        assert_eq!(Edit::Delete(vec![MarkId(99)]).apply(&mut document), Err(Refusal::NoSuchMark));
    }

    #[test]
    fn an_ink_and_a_thickness_change_the_whole_selection_in_one_step_and_the_same_ink_is_no_step() {
        let (mut document, boxed, arrow) = document();
        let both = Edit::Restyle { ids: vec![boxed, arrow], ink: Some(RED), place: Some(2), scale: 1.5, fits: Vec::new() };
        both.apply(&mut document).expect("restyled");
        let restyled = document.mark(boxed).expect("kept");
        assert_eq!((restyled.ink, restyled.width), (RED, 12.0), "thick is 8 DIPs at 150 percent");
        assert_eq!(document.mark(arrow).expect("kept").ink, RED);
        assert_eq!(document.undo_label(), Some(EditLabel::Restyled));
        both.apply(&mut document).expect("again");
        assert!(document.undo() && document.mark(boxed).expect("kept").ink == INK, "one undo takes both back");
        document.redo();
        let marks = std::sync::Arc::clone(document.marks());
        Edit::Restyle { ids: vec![boxed], ink: Some(RED), place: None, scale: 1.0, fits: Vec::new() }.apply(&mut document).expect("same");
        assert!(std::sync::Arc::ptr_eq(&marks, document.marks()), "nothing changed, no step");
    }

    fn session() -> (EditorView, Document) {
        (EditorView::restored(&EditorState::default(), (400, 300), 96, true), Document::new(400, 300).expect("a document"))
    }

    fn rectangle() -> NewMark {
        NewMark { kind: MarkKind::Rectangle { bounds: rect(100.0, 100.0, 200.0, 150.0) }, ink: INK, width: 4.0 }
    }

    #[test]
    fn a_mark_just_drawn_is_selected_and_undo_names_it_and_takes_it_back_and_redo_returns_it() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let (mut view, mut document) = session();
        let arrow = NewMark { kind: MarkKind::Arrow { from: point(0.0, 0.0), to: point(50.0, 50.0), line: false }, ink: INK, width: 4.0 };
        view.add_mark(&mut document, arrow);
        assert_eq!(view.selection().len(), 1, "a wrong colour is one click away");
        assert_eq!((view.undo, view.redo), (Some(EditLabel::Added(MarkTag::Arrow)), None));
        assert!(view.act(&mut document, &measure, EditorOutcome::Undo));
        assert!(view.selection().is_empty() && document.marks().is_empty(), "the selection follows the document");
        assert_eq!((view.undo, view.redo), (None, Some(EditLabel::Added(MarkTag::Arrow))));
        assert!(view.act(&mut document, &measure, EditorOutcome::Redo) && document.marks().len() == 1);
        assert!(!view.act(&mut document, &measure, EditorOutcome::Redo), "nothing more to redo");
        assert!(!view.act(&mut document, &measure, EditorOutcome::Ink(RED)), "a restyle of nothing selected is nothing");
    }

    #[test]
    fn a_session_of_every_edit_is_one_step_each_named_and_undo_and_redo_walk_all_of_it() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let (mut view, mut document) = session();
        view.add_mark(&mut document, rectangle());
        let id = view.selection()[0];
        assert!(view.press_key(&mut document, &measure, EditorKey::Nudge { across: 1, down: 0, big: true, held: false }));
        let grab = pull(Handle::BottomRight, point(300.0, 300.0), false);
        view.make_edit(&mut document, &Edit::Resize { id, pull: grab });
        assert!(view.act(&mut document, &measure, EditorOutcome::Ink(RED)));
        assert!(view.act(&mut document, &measure, EditorOutcome::Thickness(2)));
        assert!(view.press_key(&mut document, &measure, EditorKey::Delete));
        assert!(view.selection().is_empty() && document.marks().is_empty());
        let mut names = Vec::new();
        while document.can_undo() {
            names.push(view.undo);
            view.act(&mut document, &measure, EditorOutcome::Undo);
        }
        let added = Some(EditLabel::Added(MarkTag::Rectangle));
        assert_eq!(
            names,
            [Some(EditLabel::Deleted), Some(EditLabel::Restyled), Some(EditLabel::Restyled), Some(EditLabel::Resized), Some(EditLabel::Moved), added]
        );
        for _ in 0..5 {
            view.act(&mut document, &measure, EditorOutcome::Redo);
        }
        let last = document.mark(id).expect("back before the delete");
        assert_eq!((last.frame(), last.ink, last.width), (rect(110.0, 100.0, 300.0, 300.0), RED, 8.0));
        view.act(&mut document, &measure, EditorOutcome::Redo);
        assert!(document.marks().is_empty());
    }

    #[test]
    fn hidden_regions_keep_their_ink_and_seven_kinds_have_a_family_text_among_them() {
        let mut document = Document::new(100, 100).expect("a document");
        let solid = document.add(MarkKind::Solid { bounds: rect(0.0, 0.0, 10.0, 10.0) }, INK, 1.0).expect("solid");
        Edit::Restyle { ids: vec![solid], ink: Some(RED), place: Some(2), scale: 1.0, fits: Vec::new() }.apply(&mut document).expect("kept");
        assert_eq!(document.mark(solid).expect("kept").ink, INK);
        assert_eq!(document.undo_label(), Some(EditLabel::Added(MarkTag::Solid)), "no step was made");
        let step = Mark::new(MarkId(1), MarkKind::Step { centre: point(1.0, 1.0) }, INK, 10.0);
        assert_eq!(family_of(&step), Some(EditorTool::Step));
        let text = Mark::new(MarkId(2), MarkKind::Text { bounds: rect(0.0, 0.0, 1.0, 1.0), text: String::new(), plate: true, wrap: None }, INK, 14.0);
        assert_eq!(family_of(&text), Some(EditorTool::Text));
    }

    #[test]
    fn selected_text_takes_a_new_ink_and_size_in_one_step_each_and_is_measured_anew() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let (mut view, mut document) = session();
        let kind = MarkKind::Text { bounds: rect(10.0, 20.0, 40.0, 50.0), text: "Hello".to_owned(), plate: true, wrap: None };
        let words = document.add(kind, INK, 20.0).expect("text");
        view.add_mark(&mut document, rectangle());
        view.selection = vec![words, view.selection()[0]];
        assert!(view.act(&mut document, &measure, EditorOutcome::Thickness(2)));
        assert_eq!(document.undo_label(), Some(EditLabel::Restyled));
        let grown = document.mark(words).expect("kept");
        let extent = measure.sized_extent(SizedText { text: "Hello", size: grown.width, semibold: true, wrap: None });
        assert!(grown.width > 20.0, "large text is larger than medium");
        assert!((grown.frame().width() - extent.width - 12.0).abs() < 0.01, "the text's width and 6 DIPs a side");
        assert_eq!((grown.frame().left, grown.frame().top), (10.0, 20.0), "the corner stays");
        assert!(view.act(&mut document, &measure, EditorOutcome::Ink(RED)));
        assert!(view.act(&mut document, &measure, EditorOutcome::Undo) && document.mark(words).expect("kept").ink == INK);
        assert!(view.act(&mut document, &measure, EditorOutcome::Undo));
        assert_eq!(document.mark(words).expect("kept").frame(), rect(10.0, 20.0, 40.0, 50.0), "one step took the size and the fit back");
    }

    #[test]
    fn a_bigger_size_raises_a_narrow_wrap_to_its_least_in_the_same_step() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let (mut view, mut document) = session();
        let kind = MarkKind::Text { bounds: rect(10.0, 20.0, 52.0, 80.0), text: "Hi there".to_owned(), plate: true, wrap: Some(30.0) };
        let words = document.add(kind, INK, 14.0).expect("text");
        view.select_only(words);
        let wrap_of = |document: &Document| match &document.mark(words).expect("kept").kind {
            MarkKind::Text { wrap, .. } => *wrap,
            _ => None,
        };
        assert!(view.act(&mut document, &measure, EditorOutcome::Thickness(2)));
        let size = document.mark(words).expect("kept").width;
        assert_eq!(wrap_of(&document), Some(2.0 * size), "twice the new size, as a drag of its grip keeps");
        let frame = document.mark(words).expect("kept").frame();
        assert!((frame.width() - 2.0 * size - 12.0).abs() < 0.01, "measured at the raised wrap: {frame:?}");
        assert!(view.act(&mut document, &measure, EditorOutcome::Undo));
        assert_eq!((wrap_of(&document), document.mark(words).expect("kept").width), (Some(30.0), 14.0), "one step took both back");
    }
}
