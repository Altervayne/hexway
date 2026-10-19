//! The pointer on a field through measured caret stops: a press, a drag and
//! a double press; a click that lands where it was aimed and a drag that
//! scrolls steadily while the text slides only as far as the caret needs;
//! and the stops themselves, from the font.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::text_edit::TextEdit;
use super::text_pointer::{FieldLayout, TextPointer, slid};
use crate::render::{LogicalPoint, LogicalRect, RenderDevice, TextStyle};

fn typed(text: &str) -> TextEdit {
    let mut field = TextEdit::default();
    field.insert(text);
    field
}

fn layout() -> FieldLayout {
    // Four characters, 10 DIP each, drawn from x = 100.
    let stops = [0.0, 10.0, 20.0, 30.0, 40.0];
    let bounds = LogicalRect {
        left: 90.0,
        top: 0.0,
        right: 200.0,
        bottom: 32.0,
    };
    FieldLayout::new(bounds, 100.0, &stops)
}

#[test]
fn a_press_places_the_caret_a_drag_selects_and_a_double_press_takes_a_word() {
    let (layout, now, double) = (layout(), Instant::now(), Duration::from_millis(500));
    let mut field = typed("ab c");
    let mut pointer = TextPointer::default();
    pointer.set_double_click(double);
    let at = |x: f32| LogicalPoint { x, y: 16.0 };
    assert!(pointer.press(&mut field, Some(&layout), at(114.0), false, now));
    assert_eq!((field.caret(), field.selection()), (1, None));
    assert!(pointer.drag(&mut field, Some(&layout), at(139.0)));
    assert_eq!(field.selected_text(), "b c");
    assert!(pointer.release());
    assert!(!pointer.drag(&mut field, Some(&layout), at(100.0)), "a released press drags nothing");
    pointer.press(&mut field, Some(&layout), at(131.0), true, now + double * 2);
    assert_eq!(field.selected_text(), "b ", "Shift+press stretches from the anchor");
    let later = now + double * 4;
    pointer.press(&mut field, Some(&layout), at(102.0), false, later);
    pointer.release();
    pointer.press(&mut field, Some(&layout), at(103.0), false, later + Duration::from_millis(100));
    assert_eq!(field.selected_text(), "ab", "a double press takes the word under it");
}

#[test]
fn equal_stops_take_the_first() {
    let bounds = LogicalRect {
        left: 0.0,
        top: 0.0,
        right: 100.0,
        bottom: 32.0,
    };
    let layout = FieldLayout::new(bounds, 0.0, &[0.0, 10.0, 10.0, 20.0]);
    assert_eq!(layout.caret_at(10.0), 1);
}

/// A 30-character text of 10 DIP characters in a 100 DIP field, drawn as a
/// frame does: slid from the last frame's `kept` only as far as the caret
/// needs.
fn frame(field: &TextEdit, kept: f32) -> FieldLayout {
    let stops: Vec<f32> = (0..=30).map(|index| index as f32 * 10.0).collect();
    let shift = slid(kept, stops[field.caret()], 300.0, 100.0);
    let bounds = LogicalRect {
        left: 0.0,
        top: 0.0,
        right: 100.0,
        bottom: 32.0,
    };
    FieldLayout::new(bounds, -shift, &stops)
}

#[test]
fn a_click_lands_where_aimed_and_the_text_holds_still() {
    let mut field = typed(&"x".repeat(30));
    let mut pointer = TextPointer::default();
    let shown = frame(&field, 0.0);
    assert_eq!(shown.shift(), 200.0, "the caret at the end shows");
    pointer.press(&mut field, Some(&shown), LogicalPoint { x: 15.0, y: 16.0 }, false, Instant::now());
    assert_eq!(field.caret(), 21, "the stop under the pointer");
    let next = frame(&field, shown.shift());
    assert_eq!(next.shift(), 200.0, "nothing moved");
    assert_eq!(next.stop(field.caret()), 10.0);
}

#[test]
fn a_drag_past_the_left_edge_scrolls_a_stop_at_a_time() {
    let mut field = typed(&"x".repeat(30));
    let mut pointer = TextPointer::default();
    let mut shown = frame(&field, 0.0);
    pointer.press(&mut field, Some(&shown), LogicalPoint { x: 50.0, y: 16.0 }, false, Instant::now());
    let mut shifts = Vec::new();
    for _ in 0..5 {
        shown = frame(&field, shown.shift());
        pointer.drag(&mut field, Some(&shown), LogicalPoint { x: -5.0, y: 16.0 });
        shifts.push(frame(&field, shown.shift()).shift());
    }
    assert_eq!(shifts, [190.0, 180.0, 170.0, 160.0, 150.0], "steady, never a jump");
    assert!(field.selection().is_some());
}

#[test]
fn caret_stops_come_from_the_font_and_never_split_a_cluster() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let stops = measure.caret_stops("caf\u{E9}", TextStyle::Body);
    assert_eq!(stops.len(), 5);
    assert!(stops.windows(2).all(|pair| pair[1] > pair[0]), "every letter moves the caret: {stops:?}");
    let width = measure.measure_text("caf\u{E9}", TextStyle::Body).width;
    assert!((stops[4] - width).abs() < 0.01);
    let joined = measure.caret_stops("e\u{301}x", TextStyle::Body);
    assert_eq!(joined[1], joined[0], "a mark sits on its letter: {joined:?}");
}
