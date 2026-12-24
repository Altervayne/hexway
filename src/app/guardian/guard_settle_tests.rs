//! A guardian's end of its Hexway's hold on hands that only record, over a
//! record on disk: asked to quit by someone who then never settles, it still
//! leaves no taskbar hidden, and the next start puts auto-hide back.

// -- Std Imports --
use std::cell::Cell;
use std::path::PathBuf;
use std::time::Duration;

// -- Crate Imports --
use super::guard_settle::{GUARD_LOOKS, HoldEnd, OwnHold, end_hold};
use crate::app::takeover::recorder_harness::{HERE, Recorder, steps};
use crate::app::takeover::{SETTLE_WAIT, Settled, WayBack, settle};
use crate::config::scratch::ScratchDirectory;
use crate::config::{Hold, LastEnd, RecordRead, RestoreFile};

const OWNER: (u32, u64) = (7, 70);
const HOLD: Hold = Hold { owner_id: OWNER.0, owner_started: OWNER.1, before: 2, applied: 3, taken_at: 0 };
const OWN: OwnHold = OwnHold { owner: OWNER, end: LastEnd::Crash };
const CHECKED: Settled = Settled::Restored { checked: true };
const UNCHECKED: Settled = Settled::Restored { checked: false };

/// A record on disk that holds `hold`, and hands over it with the taskbar
/// hidden.
fn hidden(folder: &ScratchDirectory, hold: &Hold) -> (PathBuf, Recorder) {
    let path = folder.path.join("shell-restore.ini");
    RestoreFile::new(path.clone()).write_hold(HERE, hold).expect("held");
    let hands = hands_on(&path);
    (path, hands)
}

fn hands_on(path: &std::path::Path) -> Recorder {
    Recorder { state: Some(3), hidden: true, file: Some(RestoreFile::new(path.to_path_buf())), ..Recorder::default() }
}

fn seconds(count: u64) -> Option<Duration> {
    Some(Duration::from_secs(count))
}

/// End the hold with the lock free, a request made `asked` ago.
fn end_asked(hands: &mut Recorder, asked: Option<Duration>) -> HoldEnd {
    end_hold(hands, OWN, Recorder::read_record, || asked, |_| Some(()), |_, _| false)
}

/// The next start over what the guardian left.
fn next_start(path: &std::path::Path) -> (Settled, Option<u32>) {
    let mut start = hands_on(path);
    let read = start.read_record();
    let settled = settle(&mut start, &read, WayBack::NextLaunch.last_end(), |_, _| false);
    (settled, start.state)
}

#[test]
fn asked_with_room_for_a_settle_it_settles_so_an_asker_that_never_does_leaves_nothing_to_do() {
    let folder = ScratchDirectory::new("guard_settle_fits");
    let (path, mut hands) = hidden(&folder, &HOLD);
    assert_eq!(end_asked(&mut hands, seconds(1)), HoldEnd::Settled(CHECKED));
    assert!(!hands.hidden && hands.state == Some(2));
    assert!(matches!(RestoreFile::new(path).read(HERE), RecordRead::Here(record) if record.hold.is_none()));
}

#[test]
fn asked_with_explorer_silent_it_settles_once_and_never_looks_again() {
    let folder = ScratchDirectory::new("guard_settle_once");
    let (path, hands) = hidden(&folder, &HOLD);
    let mut hands = Recorder { sets_ignored: usize::MAX, ..hands };
    assert_eq!(end_asked(&mut hands, seconds(1)), HoldEnd::Settled(UNCHECKED));
    assert!(!hands.hidden, "shown at least");
    assert!(!steps(&hands).contains(&"pause 1"), "no look");
    assert_eq!(next_start(&path), (CHECKED, Some(2)), "the asker never settled");
}

#[test]
fn asked_with_no_room_for_a_settle_it_shows_the_taskbar_and_the_next_start_does_the_rest() {
    let folder = ScratchDirectory::new("guard_settle_shows");
    let (path, mut hands) = hidden(&folder, &HOLD);
    assert_eq!(end_asked(&mut hands, seconds(5)), HoldEnd::Left);
    assert_eq!((steps(&hands), hands.hidden), (vec!["show"], false), "nothing that waits on Explorer");
    assert_eq!(next_start(&path), (CHECKED, Some(2)), "the asker never settled");
}

#[test]
fn another_hexway_s_taskbar_is_never_shown() {
    let folder = ScratchDirectory::new("guard_settle_others");
    let (_, mut hands) = hidden(&folder, &Hold { owner_id: 9, owner_started: 90, ..HOLD });
    for asked in [seconds(5), seconds(1), None] {
        assert_eq!(end_asked(&mut hands, asked), HoldEnd::Gone, "{asked:?}");
        assert!(hands.steps.is_empty() && hands.hidden, "{asked:?}");
    }
    let released = folder.path.join("released.ini");
    let mut file = RestoreFile::new(released.clone());
    file.write_hold(HERE, &HOLD).expect("held");
    file.write_release(HERE, LastEnd::Clean, 0).expect("released");
    assert_eq!(end_asked(&mut hands_on(&released), seconds(5)), HoldEnd::Gone, "given back by its own Hexway");
}

#[test]
fn a_settle_begins_only_while_it_still_ends_a_second_within_the_asker_s_wait() {
    let folder = ScratchDirectory::new("guard_settle_room");
    let waits = Cell::new(None);
    for (asked, wait) in [
        (None, Some(SETTLE_WAIT)),
        (seconds(0), seconds(2)),
        (seconds(1), seconds(1)),
        (seconds(2), seconds(0)),
        (Some(Duration::from_millis(2_001)), None),
        (seconds(14), None),
        (seconds(15), Some(SETTLE_WAIT)),
    ] {
        let (_, mut hands) = hidden(&folder, &HOLD);
        waits.set(None);
        let lock = |limit| {
            waits.set(Some(limit));
            Some(())
        };
        end_hold(&mut hands, OWN, Recorder::read_record, || asked, lock, |_, _| false);
        assert_eq!(waits.get(), wait, "asked {asked:?} ago: 2 s, a settle of 12 s and 1 s to spare make 15 s");
    }
}

#[test]
fn asked_while_it_waits_for_the_lock_it_counts_that_wait() {
    let folder = ScratchDirectory::new("guard_settle_lock");
    let (_, mut hands) = hidden(&folder, &HOLD);
    let asked = Cell::new(None);
    let late = |_| {
        asked.set(seconds(6));
        Some(())
    };
    assert_eq!(end_hold(&mut hands, OWN, Recorder::read_record, || asked.get(), late, |_, _| false), HoldEnd::Left);
    let (_, mut hands) = hidden(&folder, &HOLD);
    let never = |_| None::<()>;
    assert_eq!(end_hold(&mut hands, OWN, Recorder::read_record, || seconds(1), never, |_, _| false), HoldEnd::Left);
    assert!(!hands.hidden);
    let (_, mut hands) = hidden(&folder, &HOLD);
    assert_eq!(end_hold(&mut hands, OWN, Recorder::read_record, || None, never, |_, _| false), HoldEnd::LockHeld);
    assert!(hands.steps.is_empty(), "whoever holds the lock has the record in hand");
}

#[test]
fn a_hexway_that_quit_with_explorer_frozen_has_its_taskbar_back_once_explorer_answers_recorded_clean() {
    let folder = ScratchDirectory::new("guard_settle_frozen");
    let (path, hands) = hidden(&folder, &HOLD);
    RestoreFile::new(path.clone()).write_intended_end(HERE, LastEnd::Clean).expect("noted by the quit");
    // Frozen for ten minutes: no read is answered and no set lands.
    let mut hands = Recorder { unanswered_reads: 600, sets_ignored: 2, ..hands };
    assert_eq!(end_asked(&mut hands, None), HoldEnd::Settled(CHECKED));
    assert_eq!((hands.hidden, hands.state), (false, Some(2)));
    let read = RestoreFile::new(path).read(HERE);
    assert!(matches!(read, RecordRead::Here(record) if record.hold.is_none() && record.last_end == Some(LastEnd::Clean)));
}

#[test]
fn an_explorer_that_never_answers_ends_the_guardian_s_looks_and_leaves_the_record() {
    let folder = ScratchDirectory::new("guard_settle_never");
    let (path, hands) = hidden(&folder, &HOLD);
    let mut hands = Recorder { state: None, sets_ignored: usize::MAX, ..hands };
    assert_eq!(end_asked(&mut hands, None), HoldEnd::Settled(UNCHECKED));
    assert_eq!(steps(&hands).iter().filter(|step| **step == "pause 1").count(), GUARD_LOOKS);
    assert_eq!(next_start(&path), (CHECKED, Some(2)));
}
