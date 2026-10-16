//! Which badges a window list slot shows, worked out at every draw from the
//! newest badge book and never kept across a change of the window model. A
//! record belongs to a window only when the handle bits and the process id
//! match, and the process start times too when both are known: a recycled
//! handle or process id never inherits another app's badge. A slot of
//! several windows shows the newest overlay, falling back on an older one
//! when the newest is cleared, and the worst progress: an error, then
//! paused, then normal (the least done first, no value counting as none),
//! then indeterminate; between equals the least done, then the newest.

// -- Std Imports --
use std::cmp::Reverse;

// -- Crate Imports --
use super::model::WindowEntry;
use crate::tray::{BadgeRecord, ProcessStamp, Progress, ProgressState};

/// Whether `record` is the badge of the window with handle `bits`, owned by
/// `process_id` that started at `started` (zero when unknown).
fn same_window<P>(record: &BadgeRecord<P>, bits: isize, process_id: u32, started: u64) -> bool {
    let both_known = record.process.started != 0 && started != 0;
    record.window == bits && record.process.id == process_id && (!both_known || record.process.started == started)
}

/// The badge record of `entry` in `records`, when one is its.
pub(in crate::app) fn badge_of<'a, P>(entry: &WindowEntry, records: &'a [BadgeRecord<P>]) -> Option<&'a BadgeRecord<P>> {
    let window = entry.window();
    records.iter().find(|record| same_window(record, window.bits(), window.process_id(), entry.process.start_time))
}

/// Whether the window `window` of the process `process` is `entry`, by the
/// rule a badge record belongs to a window.
pub(in crate::app) fn is_entry(entry: &WindowEntry, window: isize, process: ProcessStamp) -> bool {
    let named = BadgeRecord::<()> { window, process, overlay: None, progress: None };
    badge_of(entry, std::slice::from_ref(&named)).is_some()
}

/// The record whose overlay a slot of `records` shows: the newest set.
pub(in crate::app) fn group_overlay<'a, P>(records: &[&'a BadgeRecord<P>]) -> Option<&'a BadgeRecord<P>> {
    records
        .iter()
        .copied()
        .filter(|record| record.overlay.is_some())
        .max_by_key(|record| record.overlay.as_ref().map_or(0, |overlay| overlay.sequence))
}

/// The progress a slot of `records` shows: the worst.
pub(in crate::app) fn group_progress<P>(records: &[&BadgeRecord<P>]) -> Option<Progress> {
    records
        .iter()
        .filter_map(|record| record.progress)
        .min_by_key(|progress| (rank(progress.state), progress.value.unwrap_or(0), Reverse(progress.sequence)))
}

/// How bad a state is: the lowest shows first.
fn rank(state: ProgressState) -> u8 {
    match state {
        ProgressState::Error => 0,
        ProgressState::Paused => 1,
        ProgressState::Normal => 2,
        ProgressState::Indeterminate => 3,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{badge_of, group_overlay, group_progress, same_window};
    use crate::app::windows::model::WindowEntry;
    use crate::platform::{ForeignWindow, ProcessFacts, WindowFlags, WindowReading};
    use crate::tray::{BadgeRecord, Overlay, ProcessStamp, Progress, ProgressState};

    const ALL: [ProgressState; 4] = [ProgressState::Error, ProgressState::Paused, ProgressState::Normal, ProgressState::Indeterminate];

    fn record(window: isize, id: u32, started: u64) -> BadgeRecord<u32> {
        BadgeRecord { window, process: ProcessStamp { id, started }, overlay: None, progress: None }
    }

    fn with_overlay(picture: u32, sequence: u64) -> BadgeRecord<u32> {
        BadgeRecord { overlay: Some(Overlay { picture, sequence, confirmed: 0, description: None }), ..record(1, 1, 1) }
    }

    fn with_progress(state: ProgressState, value: Option<u16>, sequence: u64) -> BadgeRecord<u32> {
        BadgeRecord { progress: Some(Progress { state, value, sequence, confirmed: 0 }), ..record(1, 1, 1) }
    }

    fn entry(bits: isize, process_id: u32, start_time: u64) -> WindowEntry {
        WindowEntry {
            reading: WindowReading {
                window: ForeignWindow::for_test(bits, process_id),
                cloaked: false,
                title: String::new(),
                class_name: String::new(),
                flags: WindowFlags::default(),
                screen: None,
            },
            generation: 0,
            serial: 0,
            process: ProcessFacts { image_path: String::new(), start_time },
            identity: None,
            attention: false,
            calls: Default::default(),
            last_active: 0,
            held: false,
            asked_off: false,
        }
    }

    #[test]
    fn a_badge_belongs_to_a_window_only_by_its_bits_and_process() {
        let badge = record(0x100, 10, 500);
        assert!(same_window(&badge, 0x100, 10, 500));
        assert!(!same_window(&badge, 0x200, 10, 500), "other bits");
        assert!(!same_window(&badge, 0x100, 11, 500), "a recycled handle under another process");
        assert!(!same_window(&badge, 0x100, 10, 501), "a recycled process id");
        assert!(same_window(&badge, 0x100, 10, 0), "the window's start unknown");
        assert!(same_window(&record(0x100, 10, 0), 0x100, 10, 501), "the badge's start unknown");
    }

    #[test]
    fn an_entry_finds_its_own_record_among_others() {
        let records = [record(0x100, 10, 500), record(0x200, 20, 600)];
        assert_eq!(badge_of(&entry(0x200, 20, 600), &records).map(|found| found.window), Some(0x200));
        assert!(badge_of(&entry(0x200, 21, 600), &records).is_none());
        assert!(badge_of(&entry(0x300, 20, 600), &records).is_none());
    }

    #[test]
    fn the_newest_overlay_wins_and_an_older_one_shows_once_it_is_cleared() {
        let (old, new, plain) = (with_overlay(1, 3), with_overlay(2, 7), record(1, 1, 1));
        let picture = |records: &[&BadgeRecord<u32>]| group_overlay(records).and_then(|record| record.overlay.as_ref()).map(|overlay| overlay.picture);
        assert_eq!(picture(&[&old, &new, &plain]), Some(2));
        assert_eq!(picture(&[&new, &old]), Some(2), "order of the windows does not matter");
        assert_eq!(picture(&[&old, &plain]), Some(1), "the newest cleared: the older shows");
        assert_eq!(picture(&[&plain]), None);
        assert_eq!(picture(&[]), None);
    }

    #[test]
    fn the_worse_state_wins_for_every_pair_whatever_the_values_or_order() {
        for (worse_index, worse) in ALL.iter().enumerate() {
            for better in &ALL[worse_index + 1..] {
                let (a, b) = (with_progress(*worse, Some(60_000), 1), with_progress(*better, Some(1), 9));
                assert_eq!(group_progress(&[&a, &b]).map(|shown| shown.state), Some(*worse), "{worse:?} over {better:?}");
                assert_eq!(group_progress(&[&b, &a]).map(|shown| shown.state), Some(*worse), "{worse:?} over {better:?}, reversed");
            }
        }
    }

    #[test]
    fn between_equal_states_the_least_done_wins_with_no_value_as_none_done() {
        for state in ALL {
            let (low, high) = (with_progress(state, Some(100), 1), with_progress(state, Some(200), 9));
            assert_eq!(group_progress(&[&high, &low]).and_then(|shown| shown.value), Some(100), "{state:?}");
            let unknown = with_progress(state, None, 1);
            assert_eq!(group_progress(&[&low, &unknown]).map(|shown| shown.value), Some(None), "{state:?}");
        }
    }

    #[test]
    fn between_equal_states_and_values_the_newest_wins() {
        let (older, newer) = (with_progress(ProgressState::Normal, Some(5), 2), with_progress(ProgressState::Normal, Some(5), 8));
        assert_eq!(group_progress(&[&older, &newer]).map(|shown| shown.sequence), Some(8));
        assert_eq!(group_progress(&[&newer, &older]).map(|shown| shown.sequence), Some(8));
        assert_eq!(group_progress::<u32>(&[&record(1, 1, 1)]), None, "no window with progress");
    }
}
