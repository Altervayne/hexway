//! The marks over one still, with their undo. A document is a list of states:
//! each holds the marks in order and the crop. An edit appends a state that
//! shares every untouched mark with the one before, so undo and redo move an
//! index and a whole session of undo costs pointers, never pixels. A new edit
//! drops the states ahead of the index. The document knows only the still's
//! size: the pixels live elsewhere, and the marks mean the same over any still.
//! A document over a video also holds the parts of the recording kept (`video`).

// Submodules.
mod video;

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::kept_ranges::KeptRanges;
use super::limits::{self, MAX_MARKS, MAX_TEXT_CHARS, Refusal};
use super::mark::{Mark, MarkId, MarkKind, MarkTag, TimeSpan};
use super::mosaic::clamp_block;
use super::simplify::simplify_stroke;
use super::steps;
use super::video_crop;
use crate::screen_tools::session::frame_set::{Pixel, VirtualRect};

/// What made a state, for a caption such as "Undo: arrow".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditLabel {
    Added(MarkTag),
    Moved,
    Resized,
    Restyled,
    TextEdited,
    Deleted,
    Cropped,
    Cut,
}

/// The marks and crop at one point of the session.
#[derive(Clone, Debug)]
pub struct DocumentState {
    pub marks: Arc<[Arc<Mark>]>,
    /// The part of the still an output keeps, in still pixels; marks outside
    /// it stay until the output.
    pub crop: Option<VirtualRect>,
    /// The parts of a recording an output keeps; none for a still.
    pub kept: Option<Arc<KeptRanges>>,
    /// The edit that led here; none for the untouched start.
    pub label: Option<EditLabel>,
}

/// The marks over a still of `width` by `height` pixels, and their undo.
/// A drag's preview lives outside the document: the gesture holds its own
/// copy of the mark and calls `update` once when it ends, never per pointer
/// move, so one gesture is one undo step.
#[derive(Debug)]
pub struct Document {
    width: u32,
    height: u32,
    states: Vec<DocumentState>,
    at: usize,
    clean: Option<usize>,
    next_id: u32,
}

impl Document {
    /// An empty document over a still of this size, clean. Refused when the
    /// still has no pixel or is past the size an editor opens.
    pub fn new(width: u32, height: u32) -> Result<Document, Refusal> {
        limits::open_pixels(width, height)?;
        let start = DocumentState { marks: Arc::from(Vec::new()), crop: None, kept: None, label: None };
        Ok(Document { width, height, states: vec![start], at: 0, clean: Some(0), next_id: 1 })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn state(&self) -> &DocumentState {
        &self.states[self.at]
    }

    pub fn marks(&self) -> &Arc<[Arc<Mark>]> {
        &self.state().marks
    }

    pub fn crop(&self) -> Option<VirtualRect> {
        self.state().crop
    }

    pub fn mark(&self, id: MarkId) -> Option<&Arc<Mark>> {
        self.marks().iter().find(|mark| mark.id == id)
    }

    /// The area an output covers: the crop, else the whole still.
    pub fn output_area(&self) -> VirtualRect {
        self.crop().unwrap_or(VirtualRect { left: 0, top: 0, right: self.width as i32, bottom: self.height as i32 })
    }

    // ===================
    //  Edits: each one is a single undo step, or none when it is refused.
    // ===================

    /// Adds a mark above the others. A stroke is thinned as it joins.
    pub fn add(&mut self, kind: MarkKind, ink: Pixel, width: f32) -> Result<MarkId, Refusal> {
        self.add_with_span(kind, ink, width, None)
    }

    /// `add` for a mark that shows only during `span` of a recording.
    pub fn add_with_span(&mut self, kind: MarkKind, ink: Pixel, width: f32, span: Option<TimeSpan>) -> Result<MarkId, Refusal> {
        self.span_fits(span)?;
        let marks = self.marks();
        if marks.len() >= MAX_MARKS {
            return Err(Refusal::Marks);
        }
        if matches!(kind, MarkKind::Step { .. }) && !steps::has_room(marks) {
            return Err(Refusal::Steps);
        }
        let id = MarkId(self.next_id);
        let mark = admit(Mark { span, ..Mark::new(id, kind, ink, width) })?;
        let mut next: Vec<Arc<Mark>> = marks.to_vec();
        self.next_id += 1;
        let label = EditLabel::Added(mark.tag());
        next.push(Arc::new(mark));
        self.push(next, self.crop(), label);
        Ok(id)
    }

    /// Replaces each of the marks `ids` by `change` of it, keeping its id and
    /// its place in the order. Nothing happens unless every id is present and
    /// every result is admitted: it keeps its kind, holds real numbers and
    /// respects the caps. A change that alters nothing adds no undo step.
    pub fn update(&mut self, ids: &[MarkId], label: EditLabel, change: impl Fn(&Mark) -> Mark) -> Result<(), Refusal> {
        if ids.iter().any(|id| self.mark(*id).is_none()) {
            return Err(Refusal::NoSuchMark);
        }
        let mut differs = false;
        let mut next: Vec<Arc<Mark>> = Vec::with_capacity(self.marks().len());
        for mark in self.marks().iter() {
            if !ids.contains(&mark.id) {
                next.push(Arc::clone(mark));
                continue;
            }
            let changed = Mark { id: mark.id, ..change(mark) };
            if changed == **mark {
                next.push(Arc::clone(mark));
                continue;
            }
            if std::mem::discriminant(&changed.kind) != std::mem::discriminant(&mark.kind) {
                return Err(Refusal::KindChanged);
            }
            differs = true;
            self.span_fits(changed.span)?;
            next.push(Arc::new(admit(changed)?));
        }
        if differs {
            self.push(next, self.crop(), label);
        }
        Ok(())
    }

    /// Removes the marks `ids`; the steps after them renumber by themselves.
    /// Nothing happens unless every id is present.
    pub fn remove(&mut self, ids: &[MarkId]) -> Result<(), Refusal> {
        if ids.iter().any(|id| self.mark(*id).is_none()) {
            return Err(Refusal::NoSuchMark);
        }
        if !ids.is_empty() {
            let next: Vec<Arc<Mark>> = self.marks().iter().filter(|mark| !ids.contains(&mark.id)).cloned().collect();
            self.push(next, self.crop(), EditLabel::Deleted);
        }
        Ok(())
    }

    /// Sets or clears the crop, cut to the still. Refused when nothing of the
    /// still is left in it. The marks stay whole. Over a video the crop takes
    /// the video's rule (`video_crop`) instead.
    pub fn set_crop(&mut self, crop: Option<VirtualRect>) -> Result<(), Refusal> {
        let crop = match crop {
            Some(area) if self.is_video() => Some(video_crop::fit(area, self.width, self.height)?),
            Some(area) => {
                let cut = VirtualRect { left: area.left.max(0), top: area.top.max(0), right: area.right.min(self.width as i32), bottom: area.bottom.min(self.height as i32) };
                if cut.left >= cut.right || cut.top >= cut.bottom {
                    return Err(Refusal::EmptyCrop);
                }
                Some(cut)
            }
            None => None,
        };
        if crop != self.crop() {
            self.push(self.marks().to_vec(), crop, EditLabel::Cropped);
        }
        Ok(())
    }

    fn push(&mut self, marks: Vec<Arc<Mark>>, crop: Option<VirtualRect>, label: EditLabel) {
        self.states.truncate(self.at + 1);
        if self.clean.is_some_and(|clean| clean > self.at) {
            self.clean = None;
        }
        let kept = self.state().kept.clone();
        self.states.push(DocumentState { marks: Arc::from(marks), crop, kept, label: Some(label) });
        self.at += 1;
    }

    // ===================
    //  Undo and redo run over the whole session; saving does not cut them.
    // ===================

    pub fn can_undo(&self) -> bool {
        self.at > 0
    }

    pub fn can_redo(&self) -> bool {
        self.at + 1 < self.states.len()
    }

    /// What an undo would take back, or none at the start.
    pub fn undo_label(&self) -> Option<EditLabel> {
        self.state().label
    }

    /// What a redo would bring back, or none at the end.
    pub fn redo_label(&self) -> Option<EditLabel> {
        self.states.get(self.at + 1).and_then(|state| state.label)
    }

    /// Steps back one state; false at the start.
    pub fn undo(&mut self) -> bool {
        let moved = self.can_undo();
        self.at -= usize::from(moved);
        moved
    }

    /// Steps forward one state; false at the end.
    pub fn redo(&mut self) -> bool {
        let moved = self.can_redo();
        self.at += usize::from(moved);
        moved
    }

    /// Notes that the current state has been written out.
    pub fn mark_saved(&mut self) {
        self.clean = Some(self.at);
    }

    /// Whether the document differs from the state last written out. Undoing
    /// back to a written state is clean again.
    pub fn is_dirty(&self) -> bool {
        self.clean != Some(self.at)
    }
}

/// The mark as the document keeps it, or the cap or fault that refuses it: no
/// number may be NaN or infinite, a text holds at most its characters, a
/// stroke is thinned to its points and a mosaic takes an offered block size.
fn admit(mark: Mark) -> Result<Mark, Refusal> {
    if !mark.is_finite() {
        return Err(Refusal::NotFinite);
    }
    let kind = match mark.kind {
        MarkKind::Text { ref text, .. } if text.chars().count() > MAX_TEXT_CHARS => return Err(Refusal::Text),
        MarkKind::Pen { points } => MarkKind::Pen { points: simplify_stroke(&points) },
        MarkKind::Highlighter { points } => MarkKind::Highlighter { points: simplify_stroke(&points) },
        MarkKind::Mosaic { bounds, block } => MarkKind::Mosaic { bounds, block: clamp_block(block) },
        other => other,
    };
    Ok(Mark { kind, ..mark })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{Document, EditLabel};
    use crate::screen_tools::session::frame_set::{Pixel, VirtualRect};
    use crate::screen_tools::snap::editor::limits::{MAX_MARKS, MAX_STEPS, MAX_STROKE_POINTS, MAX_TEXT_CHARS, Refusal};
    use crate::screen_tools::snap::editor::mark::{MarkId, MarkKind, MarkTag, TimeSpan};
    use crate::screen_tools::snap::editor::still::{StillPoint, StillRect};
    use crate::screen_tools::snap::editor::steps::number_of;

    const INK: Pixel = Pixel { red: 255, green: 107, blue: 0 };

    fn bounds() -> StillRect {
        StillRect { left: 10.0, top: 10.0, right: 40.0, bottom: 30.0 }
    }

    fn step() -> MarkKind {
        MarkKind::Step { centre: StillPoint { x: 5.0, y: 5.0 } }
    }

    fn document() -> Document {
        Document::new(200, 100).expect("a small still")
    }

    #[test]
    fn undo_then_redo_gives_back_the_same_arcs() {
        let mut document = document();
        document.add(MarkKind::Rectangle { bounds: bounds() }, INK, 2.0).unwrap();
        document.add(MarkKind::Ellipse { bounds: bounds() }, INK, 2.0).unwrap();
        let before = Arc::clone(document.marks());
        assert!(document.undo());
        assert_eq!(document.marks().len(), 1);
        assert!(document.redo());
        assert!(Arc::ptr_eq(&before, document.marks()), "the same list");
        assert!(before.iter().zip(document.marks().iter()).all(|(old, new)| Arc::ptr_eq(old, new)));
        assert!(!document.redo());
    }

    #[test]
    fn a_state_shares_every_mark_an_edit_did_not_touch() {
        let mut document = document();
        let first = document.add(MarkKind::Rectangle { bounds: bounds() }, INK, 2.0).unwrap();
        let second = document.add(MarkKind::Ellipse { bounds: bounds() }, INK, 2.0).unwrap();
        let untouched = Arc::clone(document.mark(first).unwrap());
        document.update(&[second], EditLabel::Moved, |mark| mark.moved(5.0, 0.0)).unwrap();
        assert!(Arc::ptr_eq(&untouched, document.mark(first).unwrap()));
        assert_eq!(document.mark(second).unwrap().bounds().left, 15.0);
    }

    #[test]
    fn a_new_edit_clears_redo() {
        let mut document = document();
        let id = document.add(MarkKind::Rectangle { bounds: bounds() }, INK, 2.0).unwrap();
        document.undo();
        assert!(document.can_redo());
        document.add(MarkKind::Ellipse { bounds: bounds() }, INK, 2.0).unwrap();
        assert!(!document.can_redo());
        assert!(document.mark(id).is_none());
    }

    #[test]
    fn undo_reaches_the_base_through_saves_and_dirt_follows_the_saved_state() {
        let mut document = document();
        assert!(!document.is_dirty());
        document.add(MarkKind::Rectangle { bounds: bounds() }, INK, 2.0).unwrap();
        assert!(document.is_dirty());
        document.mark_saved();
        assert!(!document.is_dirty());
        document.add(MarkKind::Ellipse { bounds: bounds() }, INK, 2.0).unwrap();
        document.mark_saved();
        while document.undo() {}
        assert!(document.marks().is_empty(), "the base is reachable");
        assert!(document.is_dirty());
        document.redo();
        document.redo();
        assert!(!document.is_dirty(), "back on the saved state");
    }

    #[test]
    fn an_edit_over_a_redo_that_held_the_saved_state_stays_dirty() {
        let mut document = document();
        document.add(MarkKind::Rectangle { bounds: bounds() }, INK, 2.0).unwrap();
        document.mark_saved();
        document.undo();
        document.add(MarkKind::Ellipse { bounds: bounds() }, INK, 2.0).unwrap();
        document.undo();
        assert!(document.is_dirty(), "the saved state is gone for good");
    }

    #[test]
    fn a_crop_keeps_the_marks_outside_it_and_is_one_undo_step() {
        let mut document = document();
        document.add(MarkKind::Rectangle { bounds: bounds() }, INK, 2.0).unwrap();
        let outside = StillRect { left: 150.0, top: 60.0, right: 190.0, bottom: 90.0 };
        document.add(MarkKind::Rectangle { bounds: outside }, INK, 2.0).unwrap();
        document.set_crop(Some(VirtualRect { left: -20, top: 0, right: 100, bottom: 500 })).unwrap();
        assert_eq!(document.crop(), Some(VirtualRect { left: 0, top: 0, right: 100, bottom: 100 }), "cut to the still");
        assert_eq!(document.marks().len(), 2);
        assert_eq!(document.output_area(), VirtualRect { left: 0, top: 0, right: 100, bottom: 100 });
        assert_eq!(document.set_crop(Some(VirtualRect { left: 300, top: 0, right: 400, bottom: 50 })), Err(Refusal::EmptyCrop));
        document.undo();
        assert_eq!((document.crop(), document.marks().len()), (None, 2));
    }

    #[test]
    fn deleting_a_step_renumbers_the_ones_after_it_and_undo_puts_them_back() {
        let mut document = document();
        let first = document.add(step(), INK, 10.0).unwrap();
        let second = document.add(step(), INK, 10.0).unwrap();
        let third = document.add(step(), INK, 10.0).unwrap();
        document.remove(&[first]).unwrap();
        assert_eq!((number_of(document.marks(), second), number_of(document.marks(), third)), (Some(1), Some(2)));
        document.undo();
        assert_eq!(number_of(document.marks(), third), Some(3));
        assert_eq!(document.remove(&[MarkId(999)]), Err(Refusal::NoSuchMark));
    }

    #[test]
    fn every_cap_refuses_the_one_past_it_and_changes_nothing() {
        let mut document = document();
        for _ in 0..MAX_STEPS {
            document.add(step(), INK, 10.0).unwrap();
        }
        assert_eq!(document.add(step(), INK, 10.0), Err(Refusal::Steps));
        while document.marks().len() < MAX_MARKS {
            document.add(MarkKind::Rectangle { bounds: bounds() }, INK, 2.0).unwrap();
        }
        let full = Arc::clone(document.marks());
        assert_eq!(document.add(MarkKind::Rectangle { bounds: bounds() }, INK, 2.0), Err(Refusal::Marks));
        assert!(Arc::ptr_eq(&full, document.marks()));

        let mut texts = self::document();
        let text = |count: usize| MarkKind::Text { bounds: bounds(), text: "e".repeat(count), plate: true, wrap: None };
        assert!(texts.add(text(MAX_TEXT_CHARS), INK, 16.0).is_ok());
        assert_eq!(texts.add(text(MAX_TEXT_CHARS + 1), INK, 16.0), Err(Refusal::Text));
        let id = texts.marks()[0].id;
        assert_eq!(texts.update(&[id], EditLabel::TextEdited, |mark| crate::screen_tools::snap::editor::mark::Mark { kind: text(MAX_TEXT_CHARS + 1), ..mark.clone() }), Err(Refusal::Text));
        assert_eq!(texts.marks().len(), 1);

        assert!(Document::new(8000, 8000).is_ok());
        assert_eq!(Document::new(8000, 8001).unwrap_err(), Refusal::StillSize);
    }

    #[test]
    fn an_update_cannot_change_a_kind_or_slip_past_the_caps() {
        let mut document = document();
        let pen = document.add(MarkKind::Pen { points: vec![StillPoint { x: 0.0, y: 0.0 }, StillPoint { x: 5.0, y: 5.0 }] }, INK, 2.0).unwrap();
        let before = Arc::clone(document.marks());
        let to_box = |mark: &crate::screen_tools::snap::editor::mark::Mark| crate::screen_tools::snap::editor::mark::Mark { kind: MarkKind::Rectangle { bounds: bounds() }, ..mark.clone() };
        assert_eq!(document.update(&[pen], EditLabel::Restyled, to_box), Err(Refusal::KindChanged));
        assert!(Arc::ptr_eq(&before, document.marks()));
        let wavy = |mark: &crate::screen_tools::snap::editor::mark::Mark| crate::screen_tools::snap::editor::mark::Mark {
            kind: MarkKind::Pen { points: (0..20_000).map(|step| StillPoint { x: step as f32 * 0.7, y: (step as f32 * 0.9).sin() * 40.0 }).collect() },
            ..mark.clone()
        };
        document.update(&[pen], EditLabel::Resized, wavy).unwrap();
        assert!(matches!(&document.mark(pen).unwrap().kind, MarkKind::Pen { points } if points.len() <= MAX_STROKE_POINTS && points.len() > 2));
    }

    #[test]
    fn a_mosaic_block_is_clamped_to_an_offered_size() {
        let mut document = document();
        let id = document.add(MarkKind::Mosaic { bounds: bounds(), block: u32::MAX - 3 }, INK, 1.0).unwrap();
        assert!(matches!(document.mark(id).unwrap().kind, MarkKind::Mosaic { block: 20, .. }));
        document.update(&[id], EditLabel::Restyled, |mark| crate::screen_tools::snap::editor::mark::Mark { kind: MarkKind::Mosaic { bounds: bounds(), block: 0 }, ..mark.clone() }).unwrap();
        assert!(matches!(document.mark(id).unwrap().kind, MarkKind::Mosaic { block: 8, .. }));
    }

    #[test]
    fn a_number_that_is_not_real_is_refused_and_nothing_changes() {
        let mut document = document();
        let id = document.add(MarkKind::Rectangle { bounds: bounds() }, INK, 2.0).unwrap();
        let before = Arc::clone(document.marks());
        let nan = StillRect { left: f32::NAN, ..bounds() };
        assert_eq!(document.add(MarkKind::Ellipse { bounds: nan }, INK, 2.0), Err(Refusal::NotFinite));
        assert_eq!(document.add(MarkKind::Step { centre: StillPoint { x: f32::INFINITY, y: 0.0 } }, INK, 5.0), Err(Refusal::NotFinite));
        assert_eq!(document.add(MarkKind::Rectangle { bounds: bounds() }, INK, f32::NAN), Err(Refusal::NotFinite));
        assert_eq!(document.update(&[id], EditLabel::Moved, |mark| mark.moved(f32::NAN, 0.0)), Err(Refusal::NotFinite));
        assert!(Arc::ptr_eq(&before, document.marks()));
        assert!(!document.redo() && document.can_undo());
        assert_eq!(document.marks().len(), 1);
    }

    #[test]
    fn an_edit_that_changes_nothing_is_no_step_and_leaves_the_document_clean() {
        let mut document = document();
        let id = document.add(MarkKind::Rectangle { bounds: bounds() }, INK, 2.0).unwrap();
        document.mark_saved();
        document.update(&[id], EditLabel::Moved, |mark| mark.moved(0.0, 0.0)).unwrap();
        document.update(&[id], EditLabel::Restyled, |mark| mark.clone()).unwrap();
        document.update(&[], EditLabel::Moved, |mark| mark.moved(9.0, 9.0)).unwrap();
        document.remove(&[]).unwrap();
        document.set_crop(None).unwrap();
        assert!(!document.is_dirty());
        assert_eq!(document.undo_label(), Some(EditLabel::Added(MarkTag::Rectangle)));
        assert!(document.undo() && !document.undo(), "one step only");
    }

    #[test]
    fn each_state_names_the_edit_that_made_it() {
        let mut document = document();
        assert_eq!((document.undo_label(), document.redo_label()), (None, None));
        let arrow = document.add(MarkKind::Arrow { from: StillPoint { x: 0.0, y: 0.0 }, to: StillPoint { x: 9.0, y: 9.0 }, line: false }, INK, 3.0).unwrap();
        document.update(&[arrow], EditLabel::Moved, |mark| mark.moved(1.0, 1.0)).unwrap();
        document.remove(&[arrow]).unwrap();
        assert_eq!(document.undo_label(), Some(EditLabel::Deleted));
        document.undo();
        assert_eq!((document.undo_label(), document.redo_label()), (Some(EditLabel::Moved), Some(EditLabel::Deleted)));
        document.undo();
        assert_eq!((document.undo_label(), document.redo_label()), (Some(EditLabel::Added(MarkTag::Arrow)), Some(EditLabel::Moved)));
        document.set_crop(Some(VirtualRect { left: 0, top: 0, right: 10, bottom: 10 })).unwrap();
        assert_eq!((document.undo_label(), document.redo_label()), (Some(EditLabel::Cropped), None));
    }

    #[test]
    fn a_mark_can_join_with_a_time_span() {
        let mut document = document();
        let span = TimeSpan { start_ms: 1000, end_ms: 4000 };
        let timed = document.add_with_span(MarkKind::Rectangle { bounds: bounds() }, INK, 2.0, Some(span)).unwrap();
        let plain = document.add(MarkKind::Rectangle { bounds: bounds() }, INK, 2.0).unwrap();
        assert_eq!((document.mark(timed).unwrap().span, document.mark(plain).unwrap().span), (Some(span), None));
    }

    #[test]
    fn a_stroke_is_thinned_as_it_joins() {
        let mut document = document();
        let line: Vec<StillPoint> = (0..100).map(|step| StillPoint { x: step as f32, y: 3.0 }).collect();
        let id = document.add(MarkKind::Pen { points: line }, INK, 2.0).unwrap();
        assert!(matches!(&document.mark(id).unwrap().kind, MarkKind::Pen { points } if points.len() == 2));
    }
}
