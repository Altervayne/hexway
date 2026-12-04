//! The Crop tool: a rectangle over the still that an output keeps. It starts
//! as the crop the document holds, or the whole still, and a drag edits it: a
//! grip pulls one edge or corner (Shift keeps the proportions), the inside
//! moves it, and a press outside it sweeps a new one. The rectangle always lies
//! on the still. Apply writes it to the document as one undo step and Cancel
//! drops it; neither touches a mark, so what lies outside the crop is kept.
//! While the tool is armed the whole still shows under the dim and the
//! rectangle's frame, grips and size; otherwise only the crop shows.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::EditorView;
use super::edit::Pull;
use super::pointer::GRIP_SLACK;
use crate::config::EditorTool;
use crate::render::LogicalPoint;
use crate::screen_tools::{Document, Handle, Hit, Mark, MarkId, MarkKind, Pixel, StillPoint, StillRect, VirtualRect, handles, hit_at};

/// The least a crop spans across and down, in still pixels.
const MIN_SIDE: f32 = 4.0;

/// What a drag holds: the rectangle's body, one of its grips at an offset from
/// the pointer, or nothing yet, so the drag sweeps a new rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    Body,
    Grip(Handle, (f32, f32)),
    Fresh,
}

/// A drag of the rectangle, in still pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CropDrag {
    grab: Grab,
    start: StillRect,
    from: StillPoint,
    to: StillPoint,
    shift: bool,
}

/// What the Crop tool keeps between frames: the rectangle the document's crop
/// gives (the whole still with none), the one edited since, and the drag.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CropState {
    base: StillRect,
    draft: Option<StillRect>,
    drag: Option<CropDrag>,
    /// The crop changed since the canvas last laid out its zoom: the next
    /// change of the shown part refits it.
    refit: bool,
}

impl CropState {
    /// A state resting on `base`.
    pub(super) fn at(base: StillRect) -> CropState {
        CropState { base, draft: None, drag: None, refit: false }
    }

    /// Whether an edit is waiting to be applied.
    pub(super) fn has_draft(&self) -> bool {
        self.draft.is_some()
    }

    /// The edit and the drag are dropped.
    pub(super) fn cancel(&mut self) {
        (self.draft, self.drag) = (None, None);
    }

    /// Whether a drag is going.
    pub(super) fn holds(&self) -> bool {
        self.drag.is_some()
    }

    /// Drop the drag; whether there was one.
    pub(super) fn drop_drag(&mut self) -> bool {
        self.drag.take().is_some()
    }
}

/// The rectangle as a mark, which the grips, the hit test and the pull of
/// the selection already work on.
fn frame_mark(rect: StillRect) -> Mark {
    Mark::new(MarkId(0), MarkKind::Solid { bounds: rect }, Pixel { red: 0, green: 0, blue: 0 }, 1.0)
}

fn within(rect: StillRect, (width, height): (f32, f32)) -> bool {
    rect.left >= 0.0 && rect.top >= 0.0 && rect.right <= width && rect.bottom <= height
}

fn rounded(rect: StillRect) -> StillRect {
    StillRect { left: rect.left.round(), top: rect.top.round(), right: rect.right.round(), bottom: rect.bottom.round() }
}

fn size_of(rect: StillRect) -> (u32, u32) {
    (rect.width().round() as u32, rect.height().round() as u32)
}

impl CropDrag {
    /// The rectangle the drag makes as it stands, on a still of `limit` pixels.
    fn rect(&self, limit: (f32, f32)) -> StillRect {
        let start = self.start;
        match self.grab {
            Grab::Fresh => StillRect::from_corners(self.from, self.to),
            Grab::Body => {
                let across = (self.to.x - self.from.x).max(-start.left).min(limit.0 - start.right);
                let down = (self.to.y - self.from.y).max(-start.top).min(limit.1 - start.bottom);
                StillRect { left: start.left + across, top: start.top + down, right: start.right + across, bottom: start.bottom + down }
            }
            Grab::Grip(handle, grab) => {
                let to = StillPoint { x: (self.to.x + grab.0).clamp(0.0, limit.0), y: (self.to.y + grab.1).clamp(0.0, limit.1) };
                let pulled = |shift| Pull { handle, to, shift, limit }.of(&frame_mark(start)).frame();
                Some(pulled(self.shift)).filter(|held| within(*held, limit)).unwrap_or_else(|| pulled(false))
            }
        }
    }
}

impl EditorView {
    fn still_limit(&self) -> (f32, f32) {
        (self.still.0 as f32, self.still.1 as f32)
    }

    /// The rectangle the crop holds now: the drag's, else the one edited,
    /// else the document's crop or the whole still. Its edges are whole
    /// pixels, so the size shown is the size applied.
    pub(super) fn crop_rect(&self) -> StillRect {
        match self.crop.drag {
            Some(drag) => rounded(drag.rect(self.still_limit())),
            None => rounded(self.crop.draft.unwrap_or(self.crop.base)),
        }
    }

    /// Whether `mark` shows in the part of the still an output keeps.
    pub(super) fn in_crop(&self, mark: &Mark) -> bool {
        mark.bounds().meets(self.crop.base)
    }

    /// Whether Crop is armed with an edit that nothing has applied yet.
    pub(super) fn owes_crop(&self) -> bool {
        self.tool == EditorTool::Crop && self.crop.has_draft()
    }

    /// Whether the document holds a crop.
    pub(super) fn cropped(&self) -> bool {
        self.output_size() != self.still
    }

    /// The canvas shows the part it should: the zoom keeps its mode and
    /// centre across a change of the part, and refits only when the crop
    /// itself changed.
    pub(super) fn show_area(&mut self) {
        let (skip, size) = self.shown_area();
        let refit = std::mem::take(&mut self.crop.refit);
        self.zoom.show(skip, size, refit);
    }

    /// The size the strip shows while Crop is armed: the rectangle's.
    pub(super) fn crop_size(&self) -> (u32, u32) {
        size_of(self.crop_rect())
    }

    /// The size an output would have: the document's crop, else the still.
    pub(super) fn output_size(&self) -> (u32, u32) {
        size_of(self.crop.base)
    }

    /// The part of the still the canvas shows: all of it while Crop is armed,
    /// else the document's crop. Its corner and its size.
    pub(super) fn shown_area(&self) -> ((u32, u32), (u32, u32)) {
        let (width, height) = self.still_limit();
        let whole = StillRect { left: 0.0, top: 0.0, right: width, bottom: height };
        let area = if self.tool == EditorTool::Crop { whole } else { self.crop.base };
        ((area.left as u32, area.top as u32), size_of(area))
    }

    /// The rectangle the canvas draws its crop chrome for, while Crop is armed.
    pub(super) fn crop_chrome(&self) -> Option<(StillRect, (u32, u32))> {
        (self.tool == EditorTool::Crop).then(|| (self.crop_rect(), self.crop_size()))
    }

    /// The document's crop changed, or may have: the rectangle rests on it
    /// again and what was being edited is dropped.
    pub(super) fn follow_crop(&mut self, document: &Document) {
        let area = document.output_area();
        let base = StillRect { left: area.left as f32, top: area.top as f32, right: area.right as f32, bottom: area.bottom as f32 };
        if base != self.crop.base {
            self.crop = CropState { refit: true, ..CropState::at(base) };
            self.selection.retain(|id| document.mark(*id).is_some_and(|mark| mark.bounds().meets(base)));
        }
    }

    /// A press at `at` with Crop armed and no menu open, over the canvas:
    /// whether it began a drag. A grip pulls, the inside moves, and the rest
    /// of the still sweeps a new rectangle; a recording that plays pauses
    /// first.
    pub(super) fn begin_crop(&mut self, at: LogicalPoint) -> bool {
        let ready = self.tool == EditorTool::Crop && !self.menu_open && !self.zoom_menu_open && self.over_canvas(at);
        if !ready {
            return false;
        }
        let (on, exact, rect) = (self.still_point(at), self.exact_point(at), self.crop_rect());
        let grab = match self.crop_grip(at) {
            Some((handle, place)) => Grab::Grip(handle, (place.x - on.x, place.y - on.y)),
            None if rect.contains(exact) => Grab::Body,
            None if self.zoom.still_rect().contains(at) => Grab::Fresh,
            None => return false,
        };
        self.pause_for_edit();
        self.crop.drag = Some(CropDrag { grab, start: rect, from: on, to: on, shift: false });
        true
    }

    /// The rectangle's grip within reach of `at`, and where it sits.
    fn crop_grip(&self, at: LogicalPoint) -> Option<(Handle, StillPoint)> {
        let frame = frame_mark(self.crop_rect());
        match hit_at(&[Arc::new(frame.clone())], &[frame.id], self.exact_point(at), self.in_still(GRIP_SLACK), None) {
            Some(Hit::Handle(_, handle)) => handles(&frame).into_iter().find(|(held, _)| *held == handle),
            _ => None,
        }
    }

    /// With Crop armed, the grip a drag pulls, or with no drag going the
    /// one under `at`: the pointer shows its resize there.
    pub(super) fn crop_grip_at(&self, at: LogicalPoint) -> Option<Handle> {
        match self.crop.drag {
            _ if self.tool != EditorTool::Crop => None,
            Some(CropDrag { grab: Grab::Grip(handle, _), .. }) => Some(handle),
            Some(_) => None,
            None => self.crop_grip(at).map(|(handle, _)| handle),
        }
    }

    /// The pointer is at `to`, a point on the still, with Shift held or not:
    /// whether the rectangle changed.
    pub(super) fn drag_crop(&mut self, to: StillPoint, shift: bool) -> bool {
        let Some(drag) = self.crop.drag.as_mut() else {
            return false;
        };
        let changed = drag.to != to || drag.shift != shift;
        (drag.to, drag.shift) = (to, shift);
        changed
    }

    /// Shift went down or up with the pointer still: whether the rectangle
    /// changed.
    pub(super) fn hold_crop_shift(&mut self, shift: bool) -> bool {
        self.crop.drag.as_mut().is_some_and(|drag| std::mem::replace(&mut drag.shift, shift) != shift)
    }

    /// The drag ends at `to`: the rectangle it made is the one edited. A
    /// sweep too small to be a rectangle is a click and changes nothing.
    pub(super) fn end_crop(&mut self, to: StillPoint, shift: bool) {
        self.drag_crop(to, shift);
        let Some(drag) = self.crop.drag.take() else {
            return;
        };
        let rect = rounded(drag.rect(self.still_limit()));
        let click = drag.grab == Grab::Fresh && rect.width().min(rect.height()) < MIN_SIDE;
        if !click {
            self.crop.draft = (rect != self.crop.base).then_some(rect);
        }
    }

    /// Leave Crop with nothing applied, for Select; whether Crop was armed.
    pub(super) fn leave_crop(&mut self) -> bool {
        let armed = self.tool == EditorTool::Crop;
        if armed {
            self.crop.cancel();
            self.tool = EditorTool::Select;
        }
        armed
    }

    /// Write the rectangle to `document` as its crop, one undo step; a
    /// rectangle that covers the whole still clears the crop. Crop is left
    /// when it is armed. Whether the document changed.
    pub(super) fn apply_crop(&mut self, document: &mut Document) -> bool {
        let rect = self.crop_rect();
        let (width, height) = self.still_limit();
        let whole = rect.left <= 0.0 && rect.top <= 0.0 && rect.right >= width && rect.bottom >= height;
        let round = |value: f32| value.round() as i32;
        let area = VirtualRect { left: round(rect.left), top: round(rect.top), right: round(rect.right), bottom: round(rect.bottom) };
        let before = document.crop();
        if let Err(refusal) = document.set_crop((!whole).then_some(area)) {
            self.refused(refusal);
            return false;
        }
        self.crop.cancel();
        self.leave_crop();
        self.follow(document);
        document.crop() != before
    }
}
