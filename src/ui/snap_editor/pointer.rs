//! What lies under the editor's pointer, and the shape it shows there. With
//! Select armed a lone selected mark's grips come before every mark, and the
//! grip under the pointer lights. The pointer shows a grip's resize cursor,
//! a mark's or the crop's, over it and while it is pulled, the move cursor
//! over a selected mark and while the selection moves, the text cursor in an
//! open text box, while it selects, and over a text mark while Text is armed
//! or a box is open, and the arrow over the chrome, a menu or a band and
//! everywhere else.

// -- Crate Imports --
use super::EditorView;
use super::select::Drag;
use crate::config::EditorTool;
use crate::render::LogicalPoint;
use crate::screen_tools::{Document, GripShape, Handle, Hit, Mark, MarkId, MarkKind, grip_shape_of, hit_at};

/// How far from a thin mark a click still takes it, and from a grip, in DIPs.
const BODY_SLACK: f32 = 6.0;
pub(super) const GRIP_SLACK: f32 = 8.0;
/// A side shorter than this many DIPs shows no grip at its middle.
const MIDDLE_GRIP_SPAN: f32 = 32.0;

/// The shape the pointer shows over the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorPointer {
    Arrow,
    Text,
    /// A grip's resize, or a move.
    Grip(GripShape),
}

impl EditorView {
    /// Whether the grip of `mark` is drawn, and answers: a side too short
    /// to hold three grips keeps none at its middle. A text's side grips,
    /// which set its width, always show.
    pub(super) fn grip_shown(&self, mark: &Mark, handle: Handle) -> bool {
        let frame = mark.frame();
        let side = match handle {
            _ if matches!(mark.kind, MarkKind::Text { .. }) => return true,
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
            let grabbed = hit_at(marks, &[*lone], exact, self.in_still(GRIP_SLACK), self.now_ms());
            let shown = |hit: &Hit| match hit {
                Hit::Handle(id, handle) => document.mark(*id).is_some_and(|mark| self.grip_shown(mark, *handle)),
                Hit::Body(_) => false,
            };
            if grabbed.as_ref().is_some_and(shown) {
                return grabbed;
            }
        }
        hit_at(document.marks(), &[], exact, self.in_still(BODY_SLACK), self.now_ms())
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

    /// The shape the pointer shows at `at`. A drag keeps its shape wherever
    /// the pointer goes.
    pub fn pointer_at(&self, document: &Document, at: LogicalPoint) -> EditorPointer {
        match self.drag {
            Some(Drag::Resize { handle, .. } | Drag::Wrap { handle, .. }) => return EditorPointer::Grip(grip_shape_of(handle)),
            Some(Drag::Move { .. }) => return EditorPointer::Grip(GripShape::Move),
            Some(Drag::Text) => return EditorPointer::Text,
            Some(Drag::Marquee { .. }) | None => {}
        }
        let crop_grip = || self.crop_grip_at(at).map_or(EditorPointer::Arrow, |handle| EditorPointer::Grip(grip_shape_of(handle)));
        if self.crop.holds() {
            return crop_grip();
        }
        let covered = self.menu_open || self.zoom_menu_open || self.ink_popup.is_some() || self.band.is_some();
        if covered || self.target_at(at).is_some() || !self.over_canvas(at) {
            return EditorPointer::Arrow;
        }
        if self.tool == EditorTool::Crop {
            return crop_grip();
        }
        if self.in_box(at) {
            return EditorPointer::Text;
        }
        let is_text = |id: MarkId| document.mark(id).is_some_and(|mark| matches!(mark.kind, MarkKind::Text { .. }));
        let writing = self.tool == EditorTool::Text || self.text_box.is_some();
        match self.pick(document, at) {
            Some(Hit::Body(id)) if writing && is_text(id) => EditorPointer::Text,
            Some(Hit::Handle(_, handle)) => EditorPointer::Grip(grip_shape_of(handle)),
            Some(Hit::Body(id)) if self.tool == EditorTool::Select && self.selection.contains(&id) => EditorPointer::Grip(GripShape::Move),
            _ => EditorPointer::Arrow,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::EditorPointer;
    use crate::config::{EditorState, EditorTool};
    use crate::render::{LogicalPoint, LogicalRect, RenderDevice};
    use crate::screen_tools::{Document, GripShape, MarkKind, Pixel, StillRect};
    use crate::ui::snap_editor::{EditorTarget, EditorView};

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

    /// A box and a one-line text.
    fn document() -> Document {
        let mut document = Document::new(400, 300).expect("a document");
        document.add(MarkKind::Rectangle { bounds: rect(60.0, 60.0, 200.0, 140.0) }, INK, 4.0).expect("rectangle");
        let text = MarkKind::Text { bounds: rect(250.0, 200.0, 330.0, 224.0), text: "Hi".to_owned(), plate: true, wrap: None };
        document.add(text, INK, 14.0).expect("text");
        document
    }

    #[test]
    fn each_grip_of_a_lone_selected_mark_shows_its_resize_and_its_body_the_move() {
        let document = document();
        let mut view = view();
        view.select_only(document.marks()[0].id);
        let shape = |view: &EditorView, x: f32, y: f32| view.pointer_at(&document, at(x, y));
        assert_eq!(shape(&view, 200.0, 140.0), EditorPointer::Grip(GripShape::NwSe));
        assert_eq!(shape(&view, 60.0, 140.0), EditorPointer::Grip(GripShape::NeSw));
        assert_eq!(shape(&view, 130.0, 60.0), EditorPointer::Grip(GripShape::Vertical));
        assert_eq!(shape(&view, 200.0, 100.0), EditorPointer::Grip(GripShape::Horizontal));
        assert_eq!(shape(&view, 61.0, 80.0), EditorPointer::Grip(GripShape::Move), "its edge, a selected body");
        assert_eq!(shape(&view, 300.0, 40.0), EditorPointer::Arrow, "empty canvas");
        assert_eq!(shape(&view, 260.0, 212.0), EditorPointer::Arrow, "a mark not selected");
        view.hits = vec![(LogicalRect { left: 0.0, top: 0.0, right: 2000.0, bottom: 2000.0 }, EditorTarget::Copy)];
        assert_eq!(shape(&view, 200.0, 140.0), EditorPointer::Arrow, "the chrome over it wins");
    }

    #[test]
    fn a_pulled_grip_keeps_its_shape_and_a_one_line_text_shows_its_side_grips() {
        let document = document();
        let mut view = view();
        let text = document.marks()[1].id;
        view.select_only(text);
        assert_eq!(view.pointer_at(&document, at(330.0, 212.0)), EditorPointer::Grip(GripShape::Horizontal), "24 high, under 32, yet shown");
        view.begin_select(&document, at(330.0, 212.0), false);
        assert_eq!(view.pointer_at(&document, at(10.0, 10.0)), EditorPointer::Grip(GripShape::Horizontal), "wherever the pointer goes");
    }

    #[test]
    fn the_text_cursor_shows_over_a_text_with_text_armed_and_in_an_open_box() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let document = document();
        let mut view = view();
        view.arm(EditorTool::Text);
        assert_eq!(view.pointer_at(&document, at(260.0, 212.0)), EditorPointer::Text);
        assert_eq!(view.pointer_at(&document, at(61.0, 80.0)), EditorPointer::Arrow, "a box mark is no text");
        assert!(view.begin_text(at(100.0, 250.0)));
        view.fit_text(&measure);
        assert_eq!(view.pointer_at(&document, at(102.0, 250.0)), EditorPointer::Text, "in the open box");
    }

    #[test]
    fn the_crop_s_grips_show_the_resize_cursors_of_a_mark_s_and_keep_them_while_pulled() {
        let document = Document::new(400, 300).expect("a document");
        let mut view = view();
        view.arm(EditorTool::Crop);
        let shape = |view: &EditorView, x: f32, y: f32| view.pointer_at(&document, at(x, y));
        assert_eq!(shape(&view, 400.0, 300.0), EditorPointer::Grip(GripShape::NwSe));
        assert_eq!(shape(&view, 400.0, 0.0), EditorPointer::Grip(GripShape::NeSw));
        assert_eq!(shape(&view, 200.0, 0.0), EditorPointer::Grip(GripShape::Vertical));
        assert_eq!(shape(&view, 0.0, 150.0), EditorPointer::Grip(GripShape::Horizontal));
        assert_eq!(shape(&view, 200.0, 150.0), EditorPointer::Arrow, "its inside");
        assert!(view.begin_crop(at(0.0, 150.0)));
        assert_eq!(shape(&view, 200.0, 150.0), EditorPointer::Grip(GripShape::Horizontal), "wherever the pointer goes");
    }
}
