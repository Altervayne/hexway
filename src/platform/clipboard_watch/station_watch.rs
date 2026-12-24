//! A watch over the tests' own clipboard (`private_station`), and what it
//! captured.

// -- Std Imports --
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::loop_script::keeping_all;
use super::private_station::{assert_private, enter_thread};
use super::station_programs::{PATIENCE, pump};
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

pub(super) fn assert_nothing(watch: &ClipboardWatch, when: &str) {
    pump(SETTLES);
    let taken = watch.take_captures();
    assert!(taken.captures.is_empty() && taken.dropped == 0, "{when}: {taken:?}");
}
