//! The watch of the restore record's folder: a record deleted wakes the app,
//! its folder deleted does too, a watch that ended is armed once more and
//! then given up, and while none runs the second's look is the net.

// -- Std Imports --
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

// -- Crate Imports --
use super::record_watch::{EndStep, RecordWatch, RecordWatchSide, after_end, record_gone};
use crate::config::scratch::ScratchDirectory;

/// Long enough for a notification and its settle delay, on a loaded machine.
const WAKE_LIMIT: Duration = Duration::from_secs(10);

/// A watch of `folder` and the receiver of its wakes.
fn watch_of(folder: &std::path::Path) -> (RecordWatch, Receiver<()>) {
    let (sender, receiver) = channel::<()>();
    let watch = RecordWatch::start(folder, move || {
        let _ = sender.send(());
    })
    .expect("the watch thread starts");
    (watch, receiver)
}

#[test]
fn a_record_deleted_while_watched_wakes_the_app_and_is_gone() {
    let scratch = ScratchDirectory::new("record_deleted_wakes");
    let record = scratch.write("shell-restore.ini", b"held = yes\n");
    let (watch, wakes) = watch_of(&scratch.path);
    wakes.recv_timeout(WAKE_LIMIT).expect("armed, the watch looks once");
    let mut side = RecordWatchSide::default();
    side.begin(Some(watch));
    assert!(side.listening() && !record_gone(&record));
    std::fs::remove_file(&record).expect("the record is deletable");
    wakes.recv_timeout(WAKE_LIMIT).expect("the deletion wakes the app");
    assert!(record_gone(&record));
    assert!(side.listening(), "a running watch leaves nothing to the second's look");
    assert_eq!(side.on_wake(), None, "a wake of a running watch only looks at the record");
}

#[test]
fn the_record_s_folder_deleted_wakes_the_app() {
    let scratch = ScratchDirectory::new("record_folder_deleted_wakes");
    let folder = scratch.path.join("Hexway");
    std::fs::create_dir_all(&folder).expect("the folder");
    std::fs::write(folder.join("shell-restore.ini"), b"held = yes\n").expect("the record");
    let (_watch, wakes) = watch_of(&folder);
    wakes.recv_timeout(WAKE_LIMIT).expect("armed, the watch looks once");
    std::fs::remove_dir_all(&folder).expect("the folder is deletable");
    wakes.recv_timeout(WAKE_LIMIT).expect("the deletion wakes the app");
    assert!(record_gone(&folder.join("shell-restore.ini")));
}

#[test]
fn a_watch_that_cannot_start_is_armed_once_more_then_given_up_and_the_second_looks() {
    let scratch = ScratchDirectory::new("record_watch_cannot_start");
    let missing = scratch.path.join("no such folder");
    let (watch, wakes) = watch_of(&missing);
    wakes.recv_timeout(WAKE_LIMIT).expect("a watch that cannot arm still wakes the app");
    let mut side = RecordWatchSide::default();
    side.begin(Some(watch));
    assert!(!side.listening(), "the second's look writes a deleted record again");
    assert_eq!(side.on_wake(), Some(EndStep::Rearm));
    let (again, wakes) = watch_of(&missing);
    wakes.recv_timeout(WAKE_LIMIT).expect("it ends again");
    side.rearmed(Some(again));
    assert_eq!(side.on_wake(), Some(EndStep::FallBack));
    assert!(!side.listening(), "given up for this hold: the second's look is the net");
    assert_eq!(side.on_wake(), None, "nothing left to follow");
    side.begin(None);
    assert!(!side.listening(), "no watch, no listening");
}

#[test]
fn an_ended_watch_is_armed_once_a_hold_then_given_up_and_a_give_back_stops_it() {
    assert_eq!(after_end(false), EndStep::Rearm);
    assert_eq!(after_end(true), EndStep::FallBack);
    let scratch = ScratchDirectory::new("record_watch_stops");
    let (watch, wakes) = watch_of(&scratch.path);
    wakes.recv_timeout(WAKE_LIMIT).expect("armed");
    let mut side = RecordWatchSide::default();
    side.begin(Some(watch));
    assert!(side.listening());
    side.stop();
    assert!(!side.listening(), "a give-back stops it");
    assert!(wakes.recv_timeout(Duration::from_millis(500)).is_err(), "a stopped watch never wakes the app");
}

#[test]
fn the_app_starts_the_watch_at_the_take_stops_it_at_the_give_back_and_looks_each_second_without_one() {
    let flow = include_str!("../state/takeover/takeover_flow.rs");
    assert!(flow.contains("self.start_record_watch();"));
    assert!(flow.contains("side.record_watch.stop();"));
    let watch = include_str!("../state/takeover/takeover_watch.rs");
    assert!(watch.contains("if !self.takeover.record_watch.listening() {"));
    let record = include_str!("../state/takeover/takeover_record.rs");
    assert!(record.contains("SystemEvent::RecordFolderChanged"));
    assert!(record.contains("if !self.takeover.phase.holds() || !HELD.holds() {"), "a stray wake does nothing");
}
