//! What Hexway's guardian does at each wake, from what woke it and what the
//! restore record says. It acts only on a hold that names the Hexway it
//! watches, by process id and start time: a Hexway that ended with that hold
//! standing has the taskbar put back; a hold of another Hexway, or none, is
//! left alone and the guardian ends. A release keeps it watching while the
//! record still names its Hexway, and a quit request does not end the watch,
//! since the guardian ends once its Hexway has. Pure, with the lines it
//! leaves.

// -- Crate Imports --
use crate::app::takeover::{BY_GUARDIAN, Settled, settled_detail};
use crate::config::{RecordRead, RestoreRecord};

/// What woke the guardian.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum GuardEvent {
    /// The watched Hexway ended, or could not be opened at all.
    HexwayEnded,
    /// The Hexway said it gave the taskbar back.
    Released,
    /// A setup or the uninstaller asked the guardian to quit.
    QuitAsked,
}

/// The restore record, as it bears on the watched Hexway.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum RecordView {
    /// A hold that names the watched Hexway.
    Mine,
    /// A hold that names another process.
    Others,
    /// No hold, or none that can be told apart.
    Free,
}

/// What the guardian does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum GuardStep {
    Wait,
    /// Put the taskbar back from the record, then end.
    Settle,
    End,
}

/// The first wake, from whether the watched Hexway `opened`: one gone
/// before the open reads as ended.
pub(in crate::app) fn first_event(opened: bool) -> Option<GuardEvent> {
    (!opened).then_some(GuardEvent::HexwayEnded)
}

/// What `read` says of the Hexway process `owner`, its id and start time.
pub(in crate::app) fn record_view(read: &RecordRead, owner: (u32, u64)) -> RecordView {
    let hold = match read {
        RecordRead::Here(RestoreRecord { hold: Some(hold), .. }) | RecordRead::Newer(hold) => hold,
        _ => return RecordView::Free,
    };
    if (hold.owner_id, hold.owner_started) == owner { RecordView::Mine } else { RecordView::Others }
}

/// What to do after `event`, the record reading as `view`.
pub(in crate::app) fn judge(event: GuardEvent, view: RecordView) -> GuardStep {
    match (event, view) {
        (GuardEvent::QuitAsked, _) | (GuardEvent::Released, RecordView::Mine) => GuardStep::Wait,
        (GuardEvent::HexwayEnded, RecordView::Mine) => GuardStep::Settle,
        (GuardEvent::HexwayEnded | GuardEvent::Released, RecordView::Others | RecordView::Free) => GuardStep::End,
    }
}


/// The line left when a setup or the uninstaller asked the guardian to quit
/// as its Hexway's hold still stood, at `at`.
pub(in crate::app) fn left_line(at: i64) -> String {
    format!("hexway: guardian: asked to quit, so Windows' taskbar is shown and its auto-hide left to whoever asked (unix time {at})")
}

/// The line a settle leaves, `settled` at `at`, in seconds since 1970 UTC.
pub(in crate::app) fn settled_line(settled: Settled, at: i64) -> String {
    let detail = settled_detail(settled, BY_GUARDIAN);
    format!("hexway: guardian: Hexway ended holding Windows' taskbar, which is put back {detail} (unix time {at})")
}

/// The line left when Hexway ended while another process held the settle
/// lock past the wait, at `at`: nothing was done.
pub(in crate::app) fn lock_held_line(at: i64) -> String {
    format!("hexway: guardian: Hexway ended while another process put back or took Windows' taskbar; nothing done (unix time {at})")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GuardEvent, GuardStep, RecordView, first_event, judge, left_line, lock_held_line, record_view, settled_line};
    use crate::app::takeover::Settled;
    use crate::config::{Hold, RecordRead, RestoreRecord};

    const MINE: (u32, u64) = (7, 70);

    fn held_by(owner_id: u32, owner_started: u64) -> RecordRead {
        let hold = Hold { owner_id, owner_started, before: 2, applied: 3, taken_at: 0 };
        RecordRead::Here(RestoreRecord { hold: Some(hold), ..RestoreRecord::default() })
    }

    #[test]
    fn the_judge_acts_only_on_a_hold_of_its_own_hexway_once_it_ended() {
        let view = |read: &RecordRead| record_view(read, MINE);
        assert_eq!(judge(GuardEvent::HexwayEnded, view(&held_by(7, 70))), GuardStep::Settle, "exit with my hold");
        assert_eq!(judge(GuardEvent::HexwayEnded, view(&RecordRead::Here(RestoreRecord::default()))), GuardStep::End, "released");
        assert_eq!(judge(GuardEvent::HexwayEnded, view(&held_by(9, 90))), GuardStep::End, "another Hexway's: nothing done");
        assert_eq!(judge(GuardEvent::HexwayEnded, view(&held_by(7, 71))), GuardStep::End, "an id reused since");
        assert_eq!(judge(GuardEvent::HexwayEnded, view(&RecordRead::Absent)), GuardStep::End);
        assert_eq!(judge(GuardEvent::HexwayEnded, view(&RecordRead::Damaged)), GuardStep::End, "left to the next start");
        assert_eq!(judge(GuardEvent::HexwayEnded, view(&RecordRead::Foreign)), GuardStep::End);
    }

    #[test]
    fn a_release_ends_the_guardian_once_the_record_no_longer_names_its_hexway() {
        let view = |read: &RecordRead| record_view(read, MINE);
        assert_eq!(judge(GuardEvent::Released, view(&RecordRead::Here(RestoreRecord::default()))), GuardStep::End);
        assert_eq!(judge(GuardEvent::Released, view(&held_by(9, 90))), GuardStep::End, "a hold not naming it");
        assert_eq!(judge(GuardEvent::Released, view(&held_by(7, 70))), GuardStep::Wait, "a give-back not recorded");
    }

    #[test]
    fn a_quit_request_waits_for_the_hexway_to_end() {
        for view in [RecordView::Mine, RecordView::Others, RecordView::Free] {
            assert_eq!(judge(GuardEvent::QuitAsked, view), GuardStep::Wait, "{view:?}");
        }
    }


    #[test]
    fn a_hexway_gone_before_the_open_reads_as_ended() {
        assert_eq!(first_event(false), Some(GuardEvent::HexwayEnded));
        assert_eq!(first_event(true), None, "it is watched");
        let newer = RecordRead::Newer(Hold { owner_id: 7, owner_started: 70, before: 0, applied: 1, taken_at: 0 });
        assert_eq!(record_view(&newer, MINE), RecordView::Mine, "a newer record's hold still names it");
    }

    #[test]
    fn its_lines_name_no_path_and_say_when() {
        assert_eq!(
            settled_line(Settled::Restored { checked: true }, 1_700_000_000),
            "hexway: guardian: Hexway ended holding Windows' taskbar, which is put back \
             (settled=restored_checked by=guardian) (unix time 1700000000)"
        );
        assert!(lock_held_line(5).ends_with("nothing done (unix time 5)"));
        assert!(left_line(5).ends_with("(unix time 5)"));
    }
}
