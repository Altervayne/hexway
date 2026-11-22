//! The Text tool's box against a document: what opens it, what closes it and
//! what a close leaves, one undo step each, with the text measured on the
//! render device as the canvas measures it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::{BoxKey, ClipKey, EditorKey, EditorOutcome, EditorTarget, EditorView, TextClipboard};
use crate::config::{EditorState, EditorTool};
use crate::render::{LogicalPoint, LogicalRect, MeasureContext, RenderDevice, SizedText};
use crate::screen_tools::{DoubleClick, Document, EditLabel, MarkId, MarkKind, MarkTag, StillRect, VirtualPoint};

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

fn type_in(view: &mut EditorView, document: &mut Document, measure: &MeasureContext<'_>, text: &str) {
    for character in text.chars() {
        let key = if character == '\n' { BoxKey::NewLine } else { BoxKey::Type(character) };
        view.text_key(document, measure, key);
    }
}

/// The text a document's text mark holds, and its plate.
fn text_of(document: &Document, id: MarkId) -> (String, bool) {
    match &document.mark(id).expect("kept").kind {
        MarkKind::Text { text, plate, .. } => (text.clone(), *plate),
        other => panic!("not text: {other:?}"),
    }
}

/// A clipboard of the test's own: what was put on it, and whether a paste
/// asked for it.
#[derive(Default)]
struct FakeClipboard {
    held: Option<String>,
    asked: bool,
}

impl TextClipboard for FakeClipboard {
    fn put(&mut self, text: String) {
        self.held = Some(text);
    }

    fn ask(&mut self) {
        self.asked = true;
    }
}

/// A box opened at (100, 100) with `text` typed and closed: the mark it made.
fn written(view: &mut EditorView, document: &mut Document, measure: &MeasureContext<'_>, text: &str) -> MarkId {
    view.arm(EditorTool::Text);
    assert!(view.begin_text(at(100.0, 100.0)));
    type_in(view, document, measure, text);
    view.text_key(document, measure, BoxKey::Commit);
    view.selection[0]
}

#[test]
fn enter_makes_one_selected_text_mark_on_its_plate_and_returns_to_select_and_one_undo_takes_it_back() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    view.arm(EditorTool::Text);
    assert!(view.begin_text(at(100.0, 100.0)) && view.is_typing());
    type_in(&mut view, &mut document, &measure, "Hi\nthere");
    assert!(document.marks().is_empty(), "nothing reaches the document while typing");
    assert_eq!(view.live_marks(&document).len(), 1, "the box paints as a new mark");
    assert!(view.text_key(&mut document, &measure, BoxKey::Commit));
    assert!(!view.is_typing() && view.tool == EditorTool::Select);
    let mark = document.marks()[0].clone();
    assert_eq!(text_of(&document, mark.id), ("Hi\nthere".to_owned(), true), "the plate is on by default");
    assert_eq!((view.selection.as_slice(), mark.width), ([mark.id].as_slice(), 20.0), "medium text is 20 at 100 percent");
    let line = SizedText { text: "", size: 20.0, semibold: true, wrap: None }.line_height();
    let StillRect { top, bottom, .. } = mark.frame();
    assert!((top + 3.0 + line / 2.0 - 100.0).abs() < 0.01, "the first line's middle is where the click was");
    assert!((bottom - top - 2.0 * line - 2.0 * 3.0).abs() < 0.01, "two lines and the plate's 3 DIPs above and below");
    assert_eq!(document.undo_label(), Some(EditLabel::Added(MarkTag::Text)));
    assert!(view.act(&mut document, &measure, EditorOutcome::Undo) && document.marks().is_empty());
}

#[test]
fn a_new_box_closed_empty_leaves_nothing_and_text_armed() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    view.arm(EditorTool::Text);
    view.begin_text(at(50.0, 50.0));
    assert!(view.live_marks(&document).is_empty(), "an empty new box paints no mark");
    type_in(&mut view, &mut document, &measure, "ab");
    view.text_key(&mut document, &measure, BoxKey::Back { word: true });
    assert!(view.text_key(&mut document, &measure, BoxKey::Commit));
    assert!(!view.is_typing() && document.marks().is_empty() && !document.can_undo());
    assert_eq!(view.tool, EditorTool::Text, "the next click opens the next box");
    assert!(!view.begin_text(at(-300.0, 50.0)), "the margin round the still opens none");
}

#[test]
fn a_click_inside_places_the_caret_the_strip_s_text_options_restyle_the_box_and_a_click_away_or_a_tool_closes_it() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    view.arm(EditorTool::Text);
    view.begin_text(at(100.0, 100.0));
    type_in(&mut view, &mut document, &measure, "abc");
    let start = view.text_box.as_ref().expect("open").origin();
    assert_eq!(view.text_box.as_ref().expect("open").text.caret(), 3);
    assert!(view.press_while_typing(&mut document, &measure, (None, at(start.x + 1.0, 100.0)), false), "inside: the box keeps the press");
    assert_eq!(view.text_box.as_ref().expect("open").text.caret(), 0, "before the first letter");
    assert!(!view.press_while_typing(&mut document, &measure, (Some(EditorTarget::Ink(1)), at(0.0, -60.0)), false));
    view.press(Some(EditorTarget::Ink(1)));
    view.release(Some(EditorTarget::Ink(1)));
    view.press(Some(EditorTarget::Plate));
    view.release(Some(EditorTarget::Plate));
    let open = view.text_box.as_ref().expect("still open");
    assert_eq!((open.ink, open.plate, open.origin()), (view.brush().0, false, start), "red, bare, the text where it was");
    assert!(!view.press_while_typing(&mut document, &measure, (Some(EditorTarget::Tool(EditorTool::Pen)), at(0.0, -60.0)), false));
    assert!(!view.is_typing() && document.marks().len() == 1, "a tool closes the box: the press goes on to arm it");
    view.arm(EditorTool::Text);
    view.begin_text(at(200.0, 200.0));
    type_in(&mut view, &mut document, &measure, "d");
    assert!(view.press_while_typing(&mut document, &measure, (None, at(10.0, 10.0)), false), "a click away only closes it");
    assert_eq!((document.marks().len(), view.tool), (2, EditorTool::Select));
}

#[test]
fn a_double_click_or_enter_opens_a_text_mark_and_its_edit_is_one_undo_step() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    let id = written(&mut view, &mut document, &measure, "first");
    let rule = DoubleClick { within: Duration::from_millis(500), apart: (4, 4) };
    let (now, on) = (Instant::now(), VirtualPoint { x: 10, y: 10 });
    assert!(!view.reopen_at(&mut document, &measure, (at(104.0, 100.0), on), (now, rule)), "one click selects");
    assert!(!view.reopen_at(&mut document, &measure, (at(104.0, 100.0), on), (now + Duration::from_secs(2), rule)), "too slow");
    assert!(view.reopen_at(&mut document, &measure, (at(104.0, 100.0), on), (now + Duration::from_millis(2100), rule)));
    assert_eq!((view.tool, view.text_box.as_ref().map(|open| open.text.text())), (EditorTool::Text, Some("first".to_owned())));
    assert_eq!(view.live_marks(&document)[0].id, id, "the box paints in the mark's place");
    view.text_key(&mut document, &measure, BoxKey::SelectAll);
    type_in(&mut view, &mut document, &measure, "second");
    view.text_key(&mut document, &measure, BoxKey::Commit);
    assert_eq!((text_of(&document, id).0, document.undo_label()), ("second".to_owned(), Some(EditLabel::TextEdited)));
    assert_eq!((view.tool, view.selection.as_slice()), (EditorTool::Select, [id].as_slice()));
    assert!(view.press_key(&mut document, &measure, EditorKey::Enter), "Enter on the lone selected text mark opens it");
    view.text_key(&mut document, &measure, BoxKey::Commit);
    assert_eq!(document.undo_label(), Some(EditLabel::TextEdited), "unchanged: no step of its own");
    view.act(&mut document, &measure, EditorOutcome::Undo);
    assert_eq!((text_of(&document, id).0, document.undo_label()), ("first".to_owned(), Some(EditLabel::Added(MarkTag::Text))));
}

#[test]
fn a_mark_emptied_in_its_box_is_deleted_in_one_step_and_undo_brings_it_back() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    let id = written(&mut view, &mut document, &measure, "gone");
    assert!(view.press_key(&mut document, &measure, EditorKey::Enter));
    view.text_key(&mut document, &measure, BoxKey::SelectAll);
    view.text_key(&mut document, &measure, BoxKey::Back { word: false });
    assert!(view.live_marks(&document).iter().all(|mark| !matches!(&mark.kind, MarkKind::Text { plate: true, .. })), "no empty plate");
    view.text_key(&mut document, &measure, BoxKey::Commit);
    assert!(document.marks().is_empty() && document.undo_label() == Some(EditLabel::Deleted));
    view.act(&mut document, &measure, EditorOutcome::Undo);
    assert_eq!(text_of(&document, id), ("gone".to_owned(), true));
}

#[test]
fn up_and_down_keep_the_caret_s_place_across_lines_and_the_system_caret_follows_the_zoom() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    view.arm(EditorTool::Text);
    view.begin_text(at(100.0, 100.0));
    type_in(&mut view, &mut document, &measure, "ab\nabcd\nabc");
    let caret = |view: &EditorView| view.text_box.as_ref().expect("open").text.caret();
    view.text_key(&mut document, &measure, BoxKey::Up { extend: false });
    assert_eq!(caret(&view), 6, "after the c of the second line");
    view.text_key(&mut document, &measure, BoxKey::Up { extend: true });
    assert_eq!((caret(&view), view.text_box.as_ref().expect("open").text.selected()), (2, (2, 6)), "the first line is shorter: its end");
    view.text_key(&mut document, &measure, BoxKey::Up { extend: false });
    assert_eq!(caret(&view), 0, "above the first line: the start");
    view.text_key(&mut document, &measure, BoxKey::Down { extend: false });
    view.text_key(&mut document, &measure, BoxKey::Down { extend: false });
    view.text_key(&mut document, &measure, BoxKey::Down { extend: false });
    assert_eq!(caret(&view), 11, "below the last line: the end");
    let near = view.text_caret(&measure).expect("a caret");
    view.zoom.zoom_to(2.0, None);
    let far = view.text_caret(&measure).expect("a caret");
    assert!((far.bottom - far.top - 2.0 * (near.bottom - near.top)).abs() < 0.01, "twice as tall at 200 percent");
}

#[test]
fn a_rail_press_while_typing_closes_the_box_and_opens_no_new_one() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    view.arm(EditorTool::Text);
    view.begin_text(at(100.0, 100.0));
    type_in(&mut view, &mut document, &measure, "kept");
    let rail = LogicalPoint { x: 20.0, y: 200.0 };
    let target = Some(EditorTarget::Tool(EditorTool::Text));
    assert!(!view.press_while_typing(&mut document, &measure, (target, rail), false), "the press goes on to the rail");
    assert!(!view.is_typing() && document.marks().len() == 1, "the box closed into a mark");
    view.press(target);
    view.release(target);
    assert!(!view.begin_text(rail) && !view.is_typing(), "the rail is no place for a box");
    assert_eq!((view.tool, document.marks().len()), (EditorTool::Text, 1));
}

#[test]
fn white_space_alone_counts_as_empty_a_new_box_leaves_nothing_and_a_mark_goes() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    view.arm(EditorTool::Text);
    view.begin_text(at(100.0, 100.0));
    type_in(&mut view, &mut document, &measure, "  \n\t ");
    assert!(view.live_marks(&document).iter().all(|mark| !matches!(&mark.kind, MarkKind::Text { plate: true, .. })), "no plate");
    view.text_key(&mut document, &measure, BoxKey::Commit);
    assert!(document.marks().is_empty() && !document.can_undo() && view.tool == EditorTool::Text);
    written(&mut view, &mut document, &measure, "word");
    assert!(view.press_key(&mut document, &measure, EditorKey::Enter));
    view.text_key(&mut document, &measure, BoxKey::SelectAll);
    type_in(&mut view, &mut document, &measure, " ");
    view.text_key(&mut document, &measure, BoxKey::Commit);
    assert!(document.marks().is_empty() && document.undo_label() == Some(EditLabel::Deleted));
}

#[test]
fn a_selected_text_mark_shows_a_frame_and_its_two_side_grips_even_on_one_line() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    written(&mut view, &mut document, &measure, "moved whole");
    assert_eq!(view.tool, EditorTool::Select);
    let chrome = view.chrome(&document, &[]);
    assert_eq!((chrome.frames.len(), chrome.grips.len()), (1, 2));
}

#[test]
fn the_clipboard_keys_copy_cut_and_paste_the_box_s_selection_through_the_clipboard_seam() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    let mut clipboard = FakeClipboard::default();
    view.arm(EditorTool::Text);
    view.begin_text(at(100.0, 100.0));
    type_in(&mut view, &mut document, &measure, "hello world");
    let text = |view: &EditorView| view.text_box.as_ref().expect("open").text.text();
    assert!(!view.clip_key(&measure, ClipKey::Copy, &mut clipboard) && clipboard.held.is_none(), "nothing selected, nothing copied");
    view.text_key(&mut document, &measure, BoxKey::Left { word: true, extend: true });
    view.clip_key(&measure, ClipKey::Copy, &mut clipboard);
    assert_eq!((clipboard.held.as_deref(), text(&view)), (Some("world"), "hello world".to_owned()));
    assert!(view.clip_key(&measure, ClipKey::Cut, &mut clipboard));
    assert_eq!(text(&view), "hello ");
    assert!(!view.clip_key(&measure, ClipKey::Paste, &mut clipboard) && clipboard.asked, "a paste asks, the text comes back later");
    assert!(view.paste_text(&measure, "there\r\nfriend\u{7}"));
    assert_eq!(text(&view), "hello there\nfriend", "breaks kept, other controls dropped");
    assert!(document.marks().is_empty(), "the clipboard keys never reach the document");
}

#[test]
fn ctrl_z_in_the_box_brings_back_the_text_it_opened_with_and_the_strip_shows_the_mark_s_look() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let (mut view, mut document) = session();
    let id = written(&mut view, &mut document, &measure, "first");
    assert!(view.press_key(&mut document, &measure, EditorKey::Enter));
    let look = view.box_look().expect("a look");
    let mark = document.mark(id).expect("kept");
    assert_eq!((look.family, look.ink, look.place), (EditorTool::Text, mark.ink, 1), "medium, in the mark's ink");
    type_in(&mut view, &mut document, &measure, " draft");
    assert!(view.text_key(&mut document, &measure, BoxKey::Revert));
    assert_eq!(view.text_box.as_ref().expect("open").text.text(), "first");
    assert!(!view.text_key(&mut document, &measure, BoxKey::Revert), "one level: nothing more to revert");
    view.text_key(&mut document, &measure, BoxKey::Commit);
    assert_eq!(document.undo_label(), Some(EditLabel::Added(MarkTag::Text)), "back as it was: no step");
}
