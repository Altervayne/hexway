//! When the update's card, or the line after an update, may show: never over
//! an app in fullscreen, a presentation or a game, never behind the lock
//! screen, where nobody sees it count, never while a screen is being frozen or
//! the desk is not settled, and never with another card of Hexway's at the same
//! end of the bar. What came by itself also waits for the quiet to end; what the person asked for does not. And what the update
//! waits for before it starts Setup, from what a quit would end.

// -- Crate Imports --
use crate::app::busy_marks::BusyMarks;
use crate::ui::{CardShown, UpdateFailure, UpdateWait};

/// What keeps the card off the screen now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct DeskFacts {
    /// An app in front is in fullscreen, or one covers the card's bar.
    pub(super) fullscreen: bool,
    /// Quiet mode, a presentation, or Windows' own quiet hours.
    pub(super) quiet: bool,
    /// A screen tool holds the screen.
    pub(super) screen_tool: bool,
    /// Another card, notice or banner of Hexway's stands there.
    pub(super) other_card: bool,
    pub(super) device_lost: bool,
    pub(super) displays_settling: bool,
    /// The session is locked.
    pub(super) locked: bool,
    pub(super) quitting: bool,
}

/// Whether a card may show, one that came by itself (`unasked`) or one that
/// answers the person.
pub(super) fn may_show(facts: DeskFacts, unasked: bool) -> bool {
    let quiet = facts.quiet && unasked;
    DeskFacts { quiet, ..facts } == DeskFacts::default()
}

/// Whether `card` came without anyone asking for it.
pub(super) fn came_by_itself(card: CardShown) -> bool {
    matches!(card, CardShown::Found { .. } | CardShown::Failed(UpdateFailure::NotFinished))
}

/// What the restart would end, so the update waits for it: what cannot be had
/// back first.
pub(super) fn wait_for(marks: &BusyMarks) -> Option<UpdateWait> {
    let unsaved = if marks.exporting { UpdateWait::Export } else { UpdateWait::UnsavedEdit };
    [
        (marks.recording, UpdateWait::Recording),
        (marks.unsaved_edit, unsaved),
        (marks.routine, UpdateWait::Routine),
        (marks.trial, UpdateWait::TaskbarTrial),
        (marks.keep_or_revert, UpdateWait::KeepOrRevert),
        (marks.bluetooth, UpdateWait::Bluetooth),
    ]
    .into_iter()
    .find_map(|(busy, wait)| busy.then_some(wait))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BusyMarks, CardShown, DeskFacts, UpdateFailure, UpdateWait, came_by_itself, may_show, wait_for};

    #[test]
    fn each_thing_on_the_desk_keeps_the_card_away_and_quiet_only_what_nobody_asked_for() {
        let calm = DeskFacts::default();
        assert!(may_show(calm, true) && may_show(calm, false));
        for facts in [
            DeskFacts { fullscreen: true, ..calm },
            DeskFacts { screen_tool: true, ..calm },
            DeskFacts { other_card: true, ..calm },
            DeskFacts { device_lost: true, ..calm },
            DeskFacts { displays_settling: true, ..calm },
            DeskFacts { locked: true, ..calm },
            DeskFacts { quitting: true, ..calm },
        ] {
            assert!(!may_show(facts, true) && !may_show(facts, false), "{facts:?}");
        }
        let quiet = DeskFacts { quiet: true, ..calm };
        assert!(!may_show(quiet, true), "nothing comes by itself in the quiet");
        assert!(may_show(quiet, false), "what was asked for still answers");
    }

    #[test]
    fn a_version_found_or_not_finished_comes_by_itself_and_the_rest_answers_a_click() {
        assert!(came_by_itself(CardShown::Found { metered: false }));
        assert!(came_by_itself(CardShown::Failed(UpdateFailure::NotFinished)));
        for card in [
            CardShown::Downloading { received: 0 },
            CardShown::Ready { seconds: 10 },
            CardShown::Asking,
            CardShown::Waiting(UpdateWait::Recording),
            CardShown::Failed(UpdateFailure::ConnectionLost),
        ] {
            assert!(!came_by_itself(card), "{card:?}");
        }
    }

    #[test]
    fn the_update_waits_for_everything_the_restart_would_end_and_for_nothing_else() {
        let idle = BusyMarks::default();
        assert_eq!(wait_for(&idle), None);
        assert_eq!(wait_for(&BusyMarks { holds_taskbar: true, ..idle }), None, "the taskbar is given back");
        let waits = [
            (BusyMarks { recording: true, ..idle }, UpdateWait::Recording),
            (BusyMarks { unsaved_edit: true, ..idle }, UpdateWait::UnsavedEdit),
            (BusyMarks { routine: true, ..idle }, UpdateWait::Routine),
            (BusyMarks { trial: true, ..idle }, UpdateWait::TaskbarTrial),
            (BusyMarks { keep_or_revert: true, ..idle }, UpdateWait::KeepOrRevert),
            (BusyMarks { bluetooth: true, ..idle }, UpdateWait::Bluetooth),
        ];
        for (marks, wait) in waits {
            assert_eq!(wait_for(&marks), Some(wait));
        }
        assert_eq!(wait_for(&BusyMarks { unsaved_edit: true, exporting: true, asks_first: true, ..idle }), Some(UpdateWait::Export));
        let all = BusyMarks { recording: true, routine: true, bluetooth: true, ..idle };
        assert_eq!(wait_for(&all), Some(UpdateWait::Recording));
    }
}
