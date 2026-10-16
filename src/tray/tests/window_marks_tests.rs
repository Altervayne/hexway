//! The taskbar's requests about a window: decoded from the shell hook's
//! codes and the fullscreen mark, kept per window and process, and a window
//! with neither mark gone at once.

use crate::tray::MarkRequest::{AskedOff, Fullscreen};
use crate::tray::tests::badge_tests::WINDOW;
use crate::tray::{FULLSCREEN_MARK_MESSAGE, ProcessStamp, Refusal, WindowMarks, fullscreen_request, tab_request};

const APP: ProcessStamp = ProcessStamp { id: 10, started: 1 };

fn owner(window: isize) -> Option<ProcessStamp> {
    (window != 0).then_some(APP)
}

#[test]
fn the_requests_decode_from_the_codes_shell32_sends() {
    assert_eq!(FULLSCREEN_MARK_MESSAGE, 0x043C);
    assert_eq!(tab_request(2, 0x100), Some((0x100, AskedOff(true))), "DeleteTab");
    assert_eq!(tab_request(1, 0x100), Some((0x100, AskedOff(false))), "AddTab");
    assert_eq!(tab_request(4, 0x100), None, "ActivateTab is left alone");
    assert_eq!(tab_request(2, 0), None, "no window");
    assert_eq!(fullscreen_request(1, 0x100), Some((0x100, Fullscreen(true))));
    assert_eq!(fullscreen_request(0, 0x100), Some((0x100, Fullscreen(false))));
    assert_eq!(fullscreen_request(2, 0x100), None);
    assert_eq!(tab_request(2, 0xFFFF_FFF0), Some((-16, AskedOff(true))), "a 32-bit app's window matches its bits");
}

#[test]
fn a_window_keeps_both_marks_until_both_are_off() {
    let mut marks = WindowMarks::default();
    marks.note(WINDOW, AskedOff(true), &owner).expect("noted");
    marks.note(WINDOW, Fullscreen(true), &owner).expect("noted");
    assert!(marks.take_changed());
    let mark = marks.marks()[0];
    assert!(mark.asked_off && mark.fullscreen && mark.process == APP);
    let first = marks.marks()[0].asked;
    marks.note(WINDOW, Fullscreen(true), &owner).expect("noted");
    assert!(!marks.take_changed(), "the same mark changes nothing");
    marks.note(WINDOW, AskedOff(true), &owner).expect("noted");
    assert!(marks.take_changed(), "asked again: a new number goes out");
    assert!(marks.marks()[0].asked > first);
    marks.note(WINDOW, AskedOff(false), &owner).expect("noted");
    assert_eq!(marks.windows(), [WINDOW], "still fullscreen");
    marks.note(WINDOW, Fullscreen(false), &owner).expect("noted");
    assert!(marks.marks().is_empty(), "neither mark: gone at once");
    marks.note(0x200, AskedOff(false), &owner).expect("noted");
    assert!(marks.marks().is_empty(), "back on the taskbar is no mark");
    assert_eq!(marks.note(0, AskedOff(true), &owner), Err(Refusal::BadgeWindow));
}

#[test]
fn marks_go_with_their_window_its_process_or_the_role_and_stop_at_the_cap() {
    let mut marks = WindowMarks::default();
    marks.note(WINDOW, AskedOff(true), &owner).expect("noted");
    let reused = |_: isize| Some(ProcessStamp { id: 99, started: 5 });
    marks.prune(&reused);
    assert!(marks.marks().is_empty(), "a new process behind the bits keeps no mark");
    marks.note(WINDOW, AskedOff(true), &owner).expect("noted");
    marks.clear();
    assert!(marks.marks().is_empty() && marks.take_changed());
    for window in 1..=crate::tray::MOST_MARKED as isize {
        marks.note(window, Fullscreen(true), &owner).expect("room");
    }
    assert_eq!(marks.note(0x9999, Fullscreen(true), &owner), Err(Refusal::Flood));
    marks.note(1, Fullscreen(false), &owner).expect("a mark already held always changes");
}
