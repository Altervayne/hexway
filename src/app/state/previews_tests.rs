//! The tests of a preview's per-surface flags: what a closed surface leaves
//! behind, and what a failed hide timer leaves armed.

use super::previews::PreviewState;
use crate::platform::WindowHandle;

#[test]
fn settling_forgets_the_drags_rest_and_every_wait() {
    let bar = WindowHandle::for_test(0x40);
    let mut preview = PreviewState {
        pending: Some((bar, 3)),
        hide_armed: true,
        drag_rest: Some((bar, 3)),
        drag_left: true,
        ..PreviewState::default()
    };
    preview.settle();
    assert!(preview.pending.is_none() && !preview.hide_armed);
    assert!(preview.drag_rest.is_none() && !preview.drag_left);
}

#[test]
fn a_preview_closed_under_the_pointer_does_not_hold_the_next_one_open() {
    let mut preview = PreviewState {
        pointer_inside: true,
        ..PreviewState::default()
    };
    assert!(!preview.leaves(false), "the pointer is on the preview");
    // The surface closes with the pointer on it and sends no leave.
    preview.settle();
    // A new preview shows; the pointer leaves the bar without touching it.
    assert!(preview.leaves(false));
    assert!(!preview.leaves(true), "a window button still holds it");
}

#[test]
fn a_failed_hide_timer_leaves_the_hide_free_to_arm() {
    let mut preview = PreviewState::default();
    preview.note_hide_start(Err::<(), _>("no timer"));
    assert!(!preview.hide_armed);
    preview.note_hide_start(Ok::<(), String>(()));
    assert!(preview.hide_armed);
}
