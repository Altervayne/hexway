//! What a start or the restore command does about the record it finds. A hold nobody gave back is put
//! back from the record; a hold whose holder still runs is left to it; a
//! record that cannot be read, or none while the taskbar is hidden, changes
//! no persistent setting and only shows the taskbar; another installation's
//! record is set aside. A taskbar that reads hidden once the last hold was
//! given back clean is no lost hold, since only a checked give-back is
//! recorded: it is shown, and the record keeps its clean end. After an end
//! that was not clean, Hexway never hides the taskbar again by itself: the
//! person decides. Pure.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::way_back::{RETRY_AFTER, ShellHands, give_back, original_of};
use crate::config::{Hold, LastEnd, RecordRead, RestoreRecord, SetAside};
use crate::platform::TASKBAR_CALL_BOUND;

/// The longest one settle waits on Explorer: the reads and sets of
/// auto-hide, each as long as it may be, and the wait before the second try.
pub(in crate::app) const SETTLE_BOUND: Duration = TASKBAR_CALL_BOUND.saturating_mul(SETTLE_CALLS).saturating_add(RETRY_AFTER);
/// The reads and sets one settle makes at most: one to look, then a set and
/// a read back, twice.
const SETTLE_CALLS: u32 = 5;

/// What to do about the record found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Recovery {
    Nothing,
    /// A hold nobody gave back: put back `original`.
    Restore { original: u32 },
    /// The holder still runs: the hold is its own.
    HolderRuns,
    /// A hold may exist but its original is unknown: show the taskbar and
    /// change no setting, setting the record aside when there is one.
    ShowOnly { set_aside: Option<SetAside> },
    /// The last hold was given back clean, yet the taskbar reads hidden:
    /// show it, and leave the record's clean end as it is.
    ShowGivenBack,
    /// Another installation's held record: set aside, nothing changed.
    Foreign,
}

/// What to do about `read`, `holder_runs` telling whether a hold's holder
/// still runs, the taskbar's state reading `live`, and its main window
/// hidden or not.
pub(in crate::app) fn recovery_of(
    read: &RecordRead,
    holder_runs: impl Fn(&Hold) -> bool,
    live: Option<u32>,
    taskbar_hidden: bool,
) -> Recovery {
    let hold = match read {
        RecordRead::Here(RestoreRecord { hold: Some(hold), .. }) | RecordRead::Newer(hold) => *hold,
        RecordRead::Here(RestoreRecord { last_end: Some(LastEnd::Clean), .. }) if taskbar_hidden => return Recovery::ShowGivenBack,
        RecordRead::Absent | RecordRead::Here(_) if taskbar_hidden => return Recovery::ShowOnly { set_aside: None },
        RecordRead::Absent | RecordRead::Here(_) => return Recovery::Nothing,
        RecordRead::Foreign if taskbar_hidden => return Recovery::ShowOnly { set_aside: Some(SetAside::Foreign) },
        RecordRead::Foreign => return Recovery::Foreign,
        RecordRead::Damaged => return Recovery::ShowOnly { set_aside: Some(SetAside::Damaged) },
    };
    if holder_runs(&hold) {
        return Recovery::HolderRuns;
    }
    Recovery::Restore { original: original_of(&hold, live) }
}

/// What settling a record did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settled {
    Nothing,
    /// The taskbar was put back from the record; `checked` when auto-hide
    /// read back as put back.
    Restored { checked: bool },
    HolderRuns,
    /// Only the taskbar was shown: the record could not tell auto-hide's
    /// original.
    ShownOnly,
    Foreign,
    /// Another settle or take held the settle lock past the wait: the record
    /// was not read and nothing changed.
    LockHeld,
}

/// How the hold in `read` ended: as its own unchecked give-back noted, else
/// as its settler takes it, `end`.
fn end_of(read: &RecordRead, end: LastEnd) -> LastEnd {
    match read {
        RecordRead::Here(record) => record.intended_end.unwrap_or(end),
        _ => end,
    }
}

/// Settle the record `hands` read as `read`, a hold nobody gave back being
/// recorded as ended with `end` unless the record says how; `holder_runs`
/// tells whether a holder still runs.
pub(in crate::app) fn settle(
    hands: &mut impl ShellHands,
    read: &RecordRead,
    end: LastEnd,
    holder_runs: impl Fn(u32, u64) -> bool,
) -> Settled {
    let live = hands.taskbar_state();
    let hidden = hands.taskbar_hidden();
    match recovery_of(read, |hold| holder_runs(hold.owner_id, hold.owner_started), live, hidden) {
        Recovery::Nothing => Settled::Nothing,
        Recovery::HolderRuns => Settled::HolderRuns,
        Recovery::Restore { original } => {
            Settled::Restored { checked: give_back(hands, Some(original), end_of(read, end)).put_back }
        }
        Recovery::ShowOnly { set_aside } => {
            if let Some(kind) = set_aside {
                hands.set_record_aside(kind);
            }
            give_back(hands, None, LastEnd::Unknown);
            Settled::ShownOnly
        }
        Recovery::ShowGivenBack => {
            hands.show_taskbars();
            Settled::Nothing
        }
        Recovery::Foreign => {
            hands.set_record_aside(SetAside::Foreign);
            Settled::Foreign
        }
    }
}

/// Whether a take may follow `settled`: not while a hold's holder still
/// runs, nor while auto-hide could not be put back as it was, nor right after
/// a record that could not be read only showed the taskbar.
pub(in crate::app) fn may_take(settled: Settled) -> bool {
    matches!(settled, Settled::Nothing | Settled::Restored { checked: true } | Settled::Foreign)
}

/// Whether Hexway may hide the taskbar by itself, at a start, after the last
/// hold ended as `last_end`: only after a clean end or none. After any other,
/// the person decides.
pub(in crate::app) fn may_take_by_itself(last_end: Option<LastEnd>) -> bool {
    matches!(last_end, None | Some(LastEnd::Clean))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Recovery, Settled, may_take, may_take_by_itself, recovery_of};
    use crate::config::{Hold, LastEnd, RecordRead, RestoreRecord, SetAside};

    const HOLD: Hold = Hold { owner_id: 7, owner_started: 70, before: 2, applied: 3, taken_at: 0 };

    fn held() -> RecordRead {
        RecordRead::Here(RestoreRecord { hold: Some(HOLD), ..RestoreRecord::default() })
    }

    #[test]
    fn a_hold_nobody_gave_back_is_put_back_and_a_live_holder_keeps_its_own() {
        let gone = |_: &Hold| false;
        assert_eq!(recovery_of(&held(), gone, Some(3), false), Recovery::Restore { original: 2 }, "still as Hexway set it");
        assert_eq!(recovery_of(&held(), gone, Some(0), true), Recovery::Restore { original: 0 }, "the person changed it since");
        assert_eq!(recovery_of(&held(), gone, None, true), Recovery::Restore { original: 2 }, "unread: the record's");
        assert_eq!(recovery_of(&RecordRead::Newer(HOLD), gone, Some(3), false), Recovery::Restore { original: 2 });
        let runs = |hold: &Hold| hold.owner_id == 7 && hold.owner_started == 70;
        assert_eq!(recovery_of(&held(), runs, Some(3), true), Recovery::HolderRuns);
    }

    #[test]
    fn a_record_that_cannot_be_read_changes_no_setting() {
        let gone = |_: &Hold| false;
        assert_eq!(recovery_of(&RecordRead::Damaged, gone, Some(3), true), Recovery::ShowOnly { set_aside: Some(SetAside::Damaged) });
        assert_eq!(recovery_of(&RecordRead::Absent, gone, Some(3), true), Recovery::ShowOnly { set_aside: None }, "lost while hidden");
        assert_eq!(recovery_of(&RecordRead::Absent, gone, Some(3), false), Recovery::Nothing);
        assert_eq!(recovery_of(&RecordRead::Here(RestoreRecord::default()), gone, Some(2), false), Recovery::Nothing);
        assert_eq!(recovery_of(&RecordRead::Foreign, gone, Some(3), false), Recovery::Foreign);
        assert_eq!(
            recovery_of(&RecordRead::Foreign, gone, Some(3), true),
            Recovery::ShowOnly { set_aside: Some(SetAside::Foreign) },
            "another PC's note over a hidden taskbar: shown, no setting changed"
        );
    }

    #[test]
    fn a_hidden_taskbar_after_a_clean_end_is_no_hold_and_after_any_other_end_is_the_persons() {
        let gone = |_: &Hold| false;
        let ended = |end| RecordRead::Here(RestoreRecord { last_end: end, ..RestoreRecord::default() });
        assert_eq!(recovery_of(&ended(Some(LastEnd::Clean)), gone, Some(1), true), Recovery::ShowGivenBack);
        assert_eq!(recovery_of(&ended(Some(LastEnd::Clean)), gone, Some(1), false), Recovery::Nothing);
        for end in [None, Some(LastEnd::Crash), Some(LastEnd::Hang), Some(LastEnd::Unknown)] {
            assert_eq!(recovery_of(&ended(end), gone, Some(1), true), Recovery::ShowOnly { set_aside: None }, "{end:?}");
        }
        let held = RecordRead::Here(RestoreRecord { hold: Some(HOLD), last_end: Some(LastEnd::Clean), ..RestoreRecord::default() });
        assert_eq!(recovery_of(&held, gone, Some(3), true), Recovery::Restore { original: 2 }, "a hold is written with a clean end");
    }

    #[test]
    fn a_take_waits_for_a_hold_put_back_and_checked() {
        assert!(may_take(Settled::Nothing));
        assert!(may_take(Settled::Restored { checked: true }));
        assert!(may_take(Settled::Foreign));
        assert!(!may_take(Settled::Restored { checked: false }), "auto-hide not put back");
        assert!(!may_take(Settled::HolderRuns), "another Hexway holds it");
        assert!(!may_take(Settled::ShownOnly), "its original is unknown");
        assert!(!may_take(Settled::LockHeld), "another one settles");
    }

    #[test]
    fn an_unclean_end_blocks_a_take_by_itself() {
        assert!(may_take_by_itself(None) && may_take_by_itself(Some(LastEnd::Clean)));
        for end in [LastEnd::Crash, LastEnd::Hang, LastEnd::Unknown] {
            assert!(!may_take_by_itself(Some(end)), "{end:?}");
        }
    }
}
