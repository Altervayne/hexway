//! A text's presses and drags against a document: a side grip setting the
//! width its lines wrap at, or a double click on it clearing the width, one
//! undo step each; a press with Text armed opening a text at its caret
//! place; and a drag or a Shift press selecting the open box's text, the
//! selection then replaced or deleted, with the text measured on the render
//! device as the canvas measures it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::select::Drag;
use super::{BoxKey, EditorView};
use crate::config::{EditorState, EditorTool};
use crate::render::{LogicalPoint, LogicalRect, MeasureContext, RenderDevice};
use crate::screen_tools::{DoubleClick, Document, EditLabel, MarkId, MarkKind, StillRect, VirtualPoint};

/// A view of a 400 x 300 still at 100 percent, its middle (200, 150) under
/// (526.5, 346.5), and an empty document.
fn session() -> (EditorView, Document) {
    let mut view = EditorView::restored(&EditorState::default(), (400, 300), 96, true);
    view.zoom.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 });
    (view, Document::new(400, 300).expect("a document"))
}

/// The window's point over the still point (`x`, `y`).
fn at(x: f32, y: f32) -> LogicalPoint {
    LogicalPoint { x: 526.5 + x - 200.0, y: 346.5 + y - 150.0 }
}

/// A box opened at (`x`, 100) with `text` typed.
fn typed(view: &mut EditorView, document: &mut Document, measure: &MeasureContext<'_>, (x, text): (f32, &str)) {
    view.arm(EditorTool::Text);
    assert!(view.begin_text(at(x, 100.0)));
    for character in text.chars() {
        view.text_key(document, measure, BoxKey::Type(character));
    }
}

/// The selected text mark `text` was typed into, closed.
fn written(view: &mut EditorView, document: &mut Document, measure: &MeasureContext<'_>, text: &str) -> MarkId {
    typed(view, document, measure, (40.0, text));
    view.text_key(document, measure, BoxKey::Commit);
    view.selection()[0]
}

/// The text mark `id`'s bounds and wrap width.
fn wrap_of(document: &Document, id: MarkId) -> (StillRect, Option<f32>) {
    match &document.mark(id).expect("kept").kind {
        MarkKind::Text { bounds, wrap, .. } => (*bounds, *wrap),
        other => panic!("not text: {other:?}"),
    }
}

/// The window's point on the open box's caret before character `index`,
/// halfway down its first line.
fn caret_point(view: &EditorView, measure: &MeasureContext<'_>, index: usize) -> LogicalPoint {
    let open = view.text_box.as_ref().expect("open");
    let text = open.text.text();
    let (origin, caret) = (open.origin(), measure.sized_caret(open.sized(&text), index));
    at(origin.x + caret.left, origin.y + (caret.top + caret.bottom) / 2.0)
}

#[test]
fn a_side_grip_wraps_a_text_at_the_width_it_reaches_live_and_in_one_undo_step() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    let id = written(&mut view, &mut document, &measure, "one two three four");
    let (before, unwrapped) = wrap_of(&document, id);
    assert_eq!(unwrapped, None, "a new text runs on one line");
    let middle = (before.top + before.bottom) / 2.0;
    assert!(view.begin_select(&document, at(before.right, middle), false));
    assert!(matches!(view.drag, Some(Drag::Wrap { .. })), "a text's side grip sets its width");
    assert!(view.drag_to(&document, &measure, at(before.left + 100.0, middle), false));
    let live = view.live_marks(&document);
    let MarkKind::Text { bounds, wrap: Some(wrap), .. } = live[0].kind.clone() else {
        panic!("the preview wraps: {live:?}");
    };
    assert!((bounds.right - before.left - 100.0).abs() < 1.0, "the side follows the pointer");
    assert!((wrap - (bounds.width() - 12.0)).abs() < 0.01, "the lines wrap 6 DIPs a side in from the plate's edge");
    assert!(bounds.height() > before.height() + 10.0, "the text runs over more lines and the plate grows down");
    assert_eq!((bounds.left, bounds.top), (before.left, before.top), "the other side and the top stay");
    view.drag_to(&document, &measure, at(before.left + 120.0, middle), false);
    view.drag_to(&document, &measure, at(before.left + 100.0, middle), false);
    let edit = view.end_select(&document, at(before.left + 100.0, middle), false).expect("an edit");
    view.make_edit(&mut document, &edit);
    assert_eq!(wrap_of(&document, id), (bounds, Some(wrap)), "the document keeps what the drag showed");
    assert_eq!(document.undo_label(), Some(EditLabel::Resized));
    document.undo();
    assert_eq!(wrap_of(&document, id), (before, None), "one step for the whole drag");
}

#[test]
fn a_text_wraps_no_narrower_than_two_sizes_and_its_left_grip_keeps_the_right_side() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    let id = written(&mut view, &mut document, &measure, "narrow as can be");
    let (before, _) = wrap_of(&document, id);
    let middle = (before.top + before.bottom) / 2.0;
    view.begin_select(&document, at(before.left, middle), false);
    view.drag_to(&document, &measure, at(before.right + 50.0, middle), false);
    let edit = view.end_select(&document, at(before.right + 50.0, middle), false).expect("an edit");
    view.make_edit(&mut document, &edit);
    let (after, wrap) = wrap_of(&document, id);
    assert_eq!(wrap, Some(40.0), "two sizes of medium text");
    assert_eq!(after.right, before.right, "the left grip moves the left side alone");
    assert!((after.width() - 52.0).abs() < 0.01);
    assert!(view.reopen_selected(&document));
    assert_eq!(view.text_box.as_ref().expect("open").wrap, Some(40.0), "typing in it again keeps the width");
    view.text_key(&mut document, &measure, BoxKey::Commit);
    let (closed, kept) = wrap_of(&document, id);
    assert!(kept == Some(40.0) && (closed.right - after.right).abs() < 0.01, "and closing it too");
    view.begin_select(&document, at(after.right, middle), false);
    assert!(view.end_select(&document, at(after.right, middle), false).is_none(), "a click on a grip makes no step");
}

#[test]
fn a_drag_in_the_box_selects_and_typing_replaces_the_selection() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    typed(&mut view, &mut document, &measure, (100.0, "hello world"));
    let start = caret_point(&view, &measure, 0);
    assert!(view.press_while_typing(&mut document, &measure, (None, start), false));
    assert!(view.holds_drag(), "the press in the box holds a selecting drag");
    assert!(view.drag_to(&document, &measure, caret_point(&view, &measure, 5), false));
    assert_eq!(view.text_box.as_ref().expect("open").text.selected(), (0, 5), "the drag selects to the pointer");
    assert!(view.end_select(&document, caret_point(&view, &measure, 5), false).is_none() && !view.holds_drag());
    view.text_key(&mut document, &measure, BoxKey::Type('J'));
    assert_eq!(view.text_box.as_ref().expect("open").text.text(), "J world");
    assert!(document.marks().is_empty(), "the selection's edits stay in the box");
}

#[test]
fn a_shift_press_extends_the_selection_and_delete_takes_it_out() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    typed(&mut view, &mut document, &measure, (100.0, "hello world"));
    let place = caret_point(&view, &measure, 2);
    view.press_while_typing(&mut document, &measure, (None, place), false);
    view.end_select(&document, place, false);
    let further = caret_point(&view, &measure, 8);
    view.press_while_typing(&mut document, &measure, (None, further), true);
    assert_eq!(view.text_box.as_ref().expect("open").text.selected(), (2, 8), "Shift carries the selection from the caret");
    view.end_select(&document, further, true);
    view.text_key(&mut document, &measure, BoxKey::Forward { word: false });
    assert_eq!(view.text_box.as_ref().expect("open").text.text(), "herld", "Delete takes the selection, not a character after it");
}

#[test]
fn a_click_with_text_armed_opens_the_text_under_it_at_the_caret_place_and_off_any_text_makes_a_new_box() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    let id = written(&mut view, &mut document, &measure, "hello world");
    let (bounds, _) = wrap_of(&document, id);
    view.arm(EditorTool::Text);
    assert!(view.write_into(&document, &measure, at(bounds.left + 8.0, (bounds.top + bounds.bottom) / 2.0)));
    let fifth = caret_point(&view, &measure, 5);
    view.text_key(&mut document, &measure, BoxKey::Commit);
    view.arm(EditorTool::Text);
    assert!(view.write_into(&document, &measure, fifth), "the I-beam's promise");
    let open = view.text_box.as_ref().expect("open");
    assert_eq!((open.editing, open.text.caret(), open.text.text()), (Some(id), 5, "hello world".to_owned()), "the mark, at the place clicked");
    assert!(view.holds_drag(), "a drag from there selects");
    view.end_select(&document, fifth, false);
    view.text_key(&mut document, &measure, BoxKey::Commit);
    view.arm(EditorTool::Text);
    assert!(!view.write_into(&document, &measure, at(300.0, 250.0)), "no text there");
    assert!(view.begin_text(at(300.0, 250.0)) && view.text_box.as_ref().is_some_and(|open| open.editing.is_none()), "a new box");
    assert_eq!(document.marks().len(), 1, "nothing stacked");
}

#[test]
fn a_double_click_on_a_side_grip_clears_the_width_in_one_undo_step() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    let id = written(&mut view, &mut document, &measure, "one two three four");
    let (before, _) = wrap_of(&document, id);
    let middle = (before.top + before.bottom) / 2.0;
    view.begin_select(&document, at(before.right, middle), false);
    view.drag_to(&document, &measure, at(before.left + 100.0, middle), false);
    let edit = view.end_select(&document, at(before.left + 100.0, middle), false).expect("an edit");
    view.make_edit(&mut document, &edit);
    let wrapped = wrap_of(&document, id);
    let grip = at(wrapped.0.right, (wrapped.0.top + wrapped.0.bottom) / 2.0);
    let (rule, now, on) = (DoubleClick { within: Duration::from_millis(500), apart: (4, 4) }, Instant::now(), VirtualPoint { x: 10, y: 10 });
    assert!(!view.reopen_at(&mut document, &measure, (grip, on), (now, rule)), "one press holds the grip");
    view.begin_select(&document, grip, false);
    assert!(view.end_select(&document, grip, false).is_none());
    assert!(view.reopen_at(&mut document, &measure, (grip, on), (now + Duration::from_millis(100), rule)), "the second clears it");
    let (after, wrap) = wrap_of(&document, id);
    assert_eq!(wrap, None, "back to no wrap");
    assert!((after.right - before.right).abs() < 0.01 && (after.bottom - before.bottom).abs() < 0.01, "one line again: {after:?}");
    assert_eq!(document.undo_label(), Some(EditLabel::Resized));
    document.undo();
    assert_eq!(wrap_of(&document, id), wrapped, "one undo gives the width back");
}
