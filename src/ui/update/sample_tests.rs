//! The version, the notes and the states the update's tests and pictures
//! show.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{CardShown, UpdateEvent, UpdateFailure, UpdateMoment, UpdateState, UpdateWait};
use crate::calendar::CivilDate;
use crate::config::{UpdateNotice, UpdateVersion};

pub(in crate::ui) const AT: UpdateMoment = UpdateMoment { day: CivilDate { year: 2027, month: 1, day: 14 }, hour: 14, minute: 20 };

const NOTES: &str = "New
- Drag a file from the shelf straight into an email. It is attached without a stop on the desktop.
- Hexsnap remembers the last area you took. Press R while you capture to take it again.

Improved
- Start opens faster on a PC with many apps. The list is read once, then kept up to date.
- The clock can show the week number. Turn it on in Settings > Bar > Calendar.
- Hexboard finds words inside the names of copied files.

Fixed
- The dock no longer jumps to the main screen when another one is unplugged.
- A long song title no longer pushes the clock off a narrow bar.
- The quick ring opens under the pointer on a screen at 150 percent. It could open a little to the left.
- Dropping six files on the shelf at once keeps all six. It kept five.
- Settings keeps its size after a restart.

Good to know
- Your settings, hives and pinned apps stay as they are.";

pub(in crate::ui) fn version(text: &str) -> UpdateVersion {
    UpdateVersion::parse(text).expect("a version")
}

pub(in crate::ui) fn notice(text: &str) -> UpdateNotice {
    UpdateNotice {
        serial: 7,
        version: version(text),
        date: "2027-01-12".to_owned(),
        size: 14 << 20,
        sha256: [0; 32],
        notes: NOTES.to_owned(),
    }
}

/// Hexway 1.4.0 with 1.4.1 offered.
pub(in crate::ui) fn offered() -> UpdateState {
    let mut state = UpdateState::new(version("1.4.0"), true);
    state.hear(UpdateEvent::Answered { at: AT, offer: Some(notice("1.4.1")) }, Instant::now());
    state
}

/// Everything the card can say, each named.
pub(in crate::ui) fn every_card() -> Vec<(&'static str, CardShown)> {
    use {UpdateFailure as F, UpdateWait as W};
    let mut all = vec![
        ("found", CardShown::Found { metered: false }),
        ("found, metered", CardShown::Found { metered: true }),
        ("downloading", CardShown::Downloading { received: 6_396_314 }),
        ("ready", CardShown::Ready { seconds: 10 }),
        ("asking", CardShown::Asking),
    ];
    let waits = [
        ("recording", W::Recording),
        ("unsaved edit", W::UnsavedEdit),
        ("export", W::Export),
        ("routine", W::Routine),
        ("trial", W::TaskbarTrial),
        ("keep or revert", W::KeepOrRevert),
        ("bluetooth", W::Bluetooth),
    ];
    let failures = [
        ("lost", F::ConnectionLost),
        ("proxy", F::ProxyPassword),
        ("not signed", F::NotSigned),
        ("no room", F::NoRoom),
        ("folder", F::FolderClosed),
        ("blocked", F::SetupBlocked),
        ("held back", F::SetupHeldBack),
        ("gone", F::SetupGone),
        ("administrator", F::Administrator),
        ("not finished", F::NotFinished),
    ];
    all.extend(waits.map(|(name, why)| (name, CardShown::Waiting(why))));
    all.extend(failures.map(|(name, why)| (name, CardShown::Failed(why))));
    all
}
