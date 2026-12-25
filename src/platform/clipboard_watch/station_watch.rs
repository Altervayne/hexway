//! A watch over the tests' own clipboard (`private_station`), and what it
//! captured.

// -- Std Imports --
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::platform::clipboard::clipboard_sequence;
use super::loop_script::keeping_all;
use super::owner::{clipboard_owner, window_answers, window_lives};
use super::private_station::{assert_private, enter_thread};
use super::station_programs::{PATIENCE, closing_program, pump};
use super::watch_thread::run_clipboard_thread;
use super::{Captures, ClipboardWatch, WatchRules};

/// Long enough for a burst to settle and its copy to be looked at.
pub(super) const SETTLES: u64 = 1500;

/// Rules that exclude this very program, which makes the copies.
pub(super) fn excluding_itself() -> WatchRules {
    let program = std::env::current_exe().unwrap();
    WatchRules { excluded: vec![program.file_name().unwrap().to_string_lossy().into_owned()], ..keeping_all() }
}

pub(super) fn start(rules: WatchRules) -> ClipboardWatch {
    assert_private();
    let deadline = Instant::now() + PATIENCE;
    let watch = ClipboardWatch::on_thread(rules, |shared| {
        enter_thread();
        run_clipboard_thread(&shared, &|_| {});
    })
    .expect("the thread starts");
    while watch.shared.window.load(Ordering::SeqCst) == 0 {
        assert!(!watch.has_failed() && Instant::now() < deadline, "the watch listens");
        std::thread::sleep(Duration::from_millis(5));
    }
    watch
}

pub(super) fn wait_for_captures(watch: &ClipboardWatch) -> Captures {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let taken = watch.take_captures();
        if !taken.captures.is_empty() || taken.dropped > 0 || Instant::now() > deadline {
            return taken;
        }
        pump(10);
    }
}

/// Handle messages until the watch has looked at all that happened so far. A
/// busy PC can keep its thread from running for longer than any fixed wait.
pub(super) fn wait_for_look(watch: &ClipboardWatch, when: &str) {
    let deadline = Instant::now() + PATIENCE;
    while watch.shared.looked() != clipboard_sequence() {
        assert!(Instant::now() < deadline, "{when}: the watch is at {} of {}", watch.shared.looked(), clipboard_sequence());
        pump(10);
    }
}

/// Assert that nothing was captured or lost since the last take. A failure
/// says which kinds and how much of each, never what was copied.
pub(super) fn assert_nothing(watch: &ClipboardWatch, when: &str) {
    pump(SETTLES);
    wait_for_look(watch, when);
    let taken = watch.take_captures();
    let said: Vec<String> = taken.captures.iter().map(|capture| {
        let kinds: Vec<_> = capture.formats.iter().map(|read| (read.format, read.bytes.len())).collect();
        let owner = if capture.source.is_some() { "known" } else { "unknown" };
        format!("bytes by kind {kinds:?}, too large {:?}, owner {owner}, an item: {}", capture.too_large, capture.written_back.is_some())
    }).collect();
    let (captured, lost) = (said.len(), taken.dropped);
    assert!((captured, lost) == (0, 0), "{when}: {captured} captured and {lost} lost, at number {}: {said:?}", clipboard_sequence());
}

/// Assert that a window answers while its program runs, and never once Windows
/// has taken the clipboard from it as it closes.
pub(super) fn assert_closing_windows_are_silent(times: usize) {
    let (closing, copied, close) = closing_program(times);
    let mut half_closed = 0;
    for _ in 0..times {
        let owner = copied.recv().expect("a copy");
        let deadline = Instant::now() + PATIENCE;
        while !window_answers(&owner) {
            assert!(Instant::now() < deadline, "an open window answers");
        }
        close.send(()).expect("the program listens");
        while clipboard_owner().is_some_and(|now| now.is_window_of(&owner)) {
            assert!(Instant::now() < deadline, "it loses the clipboard");
        }
        half_closed += usize::from(window_lives(&owner));
        assert!(!window_answers(&owner), "a window past its copy answers");
    }
    closing.join().expect("the program ends");
    println!("seen without the clipboard and not gone: {half_closed} of {times}");
}
