//! The custom ink's popup against what it colours: the cell drawn hot while
//! it is open, an open text box that a press in the popup keeps and that
//! takes the colour, and the restyles of a selection the popup makes, which
//! are one undo step while it stays open.

// -- Crate Imports --
use super::ink_popup_tests::{CUSTOM, FakeClipboard, PLAIN, TRACK, click, key, lay_out, pen};
use super::{EditorOutcome, EditorTarget};
use crate::config::EditorTool;
use crate::render::{LogicalPoint, LogicalRect, RenderDevice};
use crate::screen_tools::{Document, MarkKind, Pixel, StillRect};
use crate::ui::start::{StartKey, StartKeyEvent};

#[test]
fn the_custom_cell_draws_hot_while_its_popup_is_open() {
    let mut view = pen();
    assert!(!view.opens_popup(CUSTOM));
    click(&mut view, CUSTOM);
    assert!(view.opens_popup(CUSTOM) && !view.opens_popup(EditorTarget::Ink(1)));
    view.escape();
    assert!(!view.opens_popup(CUSTOM));
}

#[test]
fn a_press_in_the_popup_keeps_the_text_box_open_and_the_colour_settled_reaches_it() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let mut document = Document::new(800, 450).expect("a document");
    let mut view = pen();
    view.zoom.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 });
    let middle = LogicalPoint { x: 526.5, y: 346.5 };
    view.arm(EditorTool::Text);
    assert!(view.begin_text(middle) && view.is_typing());
    assert!(!view.press_while_typing(&mut document, &measure, (Some(CUSTOM), middle), false));
    click(&mut view, CUSTOM);
    for target in [EditorTarget::InkPopup, EditorTarget::InkHex, EditorTarget::InkTrack(1), EditorTarget::PickInk] {
        assert!(!view.press_while_typing(&mut document, &measure, (Some(target), middle), false), "{target:?}");
        assert!(view.is_typing() && view.holds_ink_popup(), "{target:?} keeps the box");
    }
    let teal = Pixel { red: 0x3C, green: 0xC4, blue: 0xD8 };
    view.take_picked_ink(teal);
    assert_eq!(view.text_box.as_ref().expect("open").ink, teal, "the box takes the colour");
}

#[test]
fn while_the_popup_is_open_its_restyles_of_the_selection_are_one_undo_step() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let mut document = Document::new(800, 450).expect("a document");
    let red = Pixel { red: 255, green: 0, blue: 0 };
    let bounds = StillRect { left: 10.0, top: 10.0, right: 90.0, bottom: 60.0 };
    let id = document.add(MarkKind::Rectangle { bounds }, red, 4.0).expect("a rectangle");
    let mut view = pen();
    view.tool = EditorTool::Select;
    view.select_only(id);
    view.follow(&document);
    click(&mut view, CUSTOM);
    lay_out(&mut view, false);
    let mut clipboard = FakeClipboard::default();
    for character in "#3cc4d8".chars() {
        let outcome = view.ink_popup_key(StartKeyEvent::Character(character), &mut clipboard).outcome;
        view.act(&mut document, &measure, outcome);
    }
    view.focus = Some(EditorTarget::InkTrack(0));
    for _ in 0..2 {
        let outcome = key(&mut view, StartKey::Right, PLAIN);
        view.act(&mut document, &measure, outcome);
    }
    view.press(Some(EditorTarget::InkTrack(1)));
    view.hold_track(LogicalPoint { x: TRACK.left + 60.0, y: 240.0 });
    let outcome = view.release(None);
    assert!(matches!(outcome, EditorOutcome::Ink(_)), "the drag settles: {outcome:?}");
    view.act(&mut document, &measure, outcome);
    let ink = |document: &Document| document.mark(id).expect("kept").ink;
    assert_ne!(ink(&document), red);
    assert!(document.undo());
    assert_eq!(ink(&document), red, "the typing, the arrows and the drag were one step");
    assert!(document.redo());
    let popped = ink(&document);
    view.escape();
    let outcome = click(&mut view, EditorTarget::Ink(1));
    view.act(&mut document, &measure, outcome);
    assert!(document.undo());
    assert_eq!(ink(&document), popped, "a restyle after the popup closed is a step of its own");
}
