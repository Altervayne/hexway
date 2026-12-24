//! A hold whose auto-hide did not read back as put back is tried again,
//! since a busy Explorer can take a set late or not answer at all: its
//! record stays until a give-back is checked. Whoever left it unchecked
//! looks a bounded number of times, and settles again when Explorer answers:
//! a process without Hexway's bars (a setup, the uninstaller, the restore
//! command, the guardian) in its own wait, Hexway itself on its clock. A
//! record still standing after the looks is the guardian's, the next take's
//! or the next start's. Pure.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::recovery::Settled;
use super::way_back::ShellHands;

/// The looks after a give-back left unchecked, a guardian's aside.
const LOOKS: usize = 30;
/// The settles those looks lead to, at most: an Explorer that answers and
/// still ignores the set is not asked for ever.
const SETTLES: usize = 3;
/// The wait before each look of a process that settles and ends.
pub(in crate::app) const SETTLE_LOOK_EVERY: Duration = Duration::from_secs(1);
/// The wait before each of Hexway's own looks.
const OWN_LOOK_EVERY: Duration = Duration::from_secs(2);

/// The looks and settles made after a give-back left unchecked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Looks {
    looks: usize,
    settles: usize,
}

impl Looks {
    fn over(&self, most: usize) -> bool {
        self.looks >= most || self.settles >= SETTLES
    }
}

/// Run `settle` again while `settled` left auto-hide unchecked, each time
/// once Explorer answers, until `left` says that the record is another
/// process's to settle: asked before each wait, and again before each settle,
/// so nothing slow follows an answer already known. `settle` answers `Settled::LockHeld` when another
/// process has the record in hand, which is looked at again. Returns how the
/// last settle went.
pub(in crate::app) fn settle_again<Hands: ShellHands>(
    hands: &mut Hands,
    settled: Settled,
    left: impl FnMut() -> bool,
    settle: impl FnMut(&mut Hands) -> Settled,
) -> Settled {
    settle_again_within(LOOKS, hands, settled, left, settle)
}

/// Settle as `settle_again` does, with `most` looks.
pub(in crate::app) fn settle_again_within<Hands: ShellHands>(
    most: usize,
    hands: &mut Hands,
    mut settled: Settled,
    mut left: impl FnMut() -> bool,
    mut settle: impl FnMut(&mut Hands) -> Settled,
) -> Settled {
    let mut made = Looks::default();
    while settled == (Settled::Restored { checked: false }) && !made.over(most) {
        if left() {
            break;
        }
        hands.pause(SETTLE_LOOK_EVERY);
        made.looks += 1;
        let answered = hands.taskbar_state().is_some();
        if left() {
            break;
        }
        if !answered {
            continue;
        }
        match settle(hands) {
            Settled::LockHeld => {}
            // Released meanwhile, which only a checked give-back does.
            Settled::Nothing => settled = Settled::Restored { checked: true },
            again => {
                made.settles += 1;
                settled = again;
            }
        }
    }
    settled
}

/// Whether the hold of the process `owner` stands: this process's, `own`,
/// only while it keeps one or is giving it back (`own_stands`), since a
/// give-back that did not land leaves its record behind; another's while
/// that process `runs`.
pub(in crate::app) fn hold_stands(
    owner: (u32, u64),
    own: (u32, u64),
    own_stands: bool,
    runs: impl FnOnce(u32, u64) -> bool,
) -> bool {
    if owner == own { own_stands } else { runs(owner.0, owner.1) }
}

/// A give-back of Hexway's own whose record may still stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct GiveBackDue {
    made: Looks,
    next: Duration,
}

/// What a second brings a give-back still due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum DueStep {
    /// The next look is not due.
    Wait,
    /// Look at the record now.
    Look,
    /// The record is left as it stands.
    GiveUp,
}

impl GiveBackDue {
    /// A give-back is due from `now`, on the takeover's clock.
    pub(in crate::app) fn begin(now: Duration) -> GiveBackDue {
        GiveBackDue { made: Looks::default(), next: now + OWN_LOOK_EVERY }
    }

    /// What `now` brings; a look counts as made.
    pub(in crate::app) fn step(&mut self, now: Duration) -> DueStep {
        if now < self.next {
            return DueStep::Wait;
        }
        if self.made.over(LOOKS) {
            return DueStep::GiveUp;
        }
        self.made.looks += 1;
        self.next = now + OWN_LOOK_EVERY;
        DueStep::Look
    }

    /// A look led to a settle that ended at `now`, the record still standing.
    pub(in crate::app) fn settle_missed(&mut self, now: Duration) {
        self.made.settles += 1;
        self.next = now + OWN_LOOK_EVERY;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DueStep, GiveBackDue, LOOKS, SETTLES, hold_stands, settle_again};
    use crate::app::takeover::recovery::{Settled, settle};
    use crate::app::takeover::recorder_harness::{Recorder, steps};
    use crate::config::{Hold, LastEnd, RecordRead, RestoreRecord};
    use std::time::Duration;

    const UNCHECKED: Settled = Settled::Restored { checked: false };
    const CHECKED: Settled = Settled::Restored { checked: true };

    fn held() -> RecordRead {
        let hold = Hold { owner_id: 1, owner_started: 1, before: 2, applied: 3, taken_at: 0 };
        RecordRead::Here(RestoreRecord { hold: Some(hold), ..RestoreRecord::default() })
    }

    fn settle_held(hands: &mut Recorder) -> Settled {
        settle(hands, &held(), LastEnd::Crash, |_, _| false)
    }

    #[test]
    fn a_settle_an_explorer_did_not_answer_goes_again_once_it_does_with_the_person_s_own_state() {
        let mut hands = Recorder { state: Some(3), unanswered_reads: 5, sets_ignored: 2, ..Recorder::default() };
        let first = settle_held(&mut hands);
        assert_eq!(first, UNCHECKED);
        assert!(!steps(&hands).iter().any(|step| step.starts_with("release")), "the record stands");
        assert_eq!(settle_again(&mut hands, first, || false, settle_held), CHECKED);
        assert_eq!(hands.state, Some(2), "as before the take");
        assert_eq!(steps(&hands).last(), Some(&"release Crash"));
    }

    #[test]
    fn a_set_that_landed_late_reads_as_put_back_and_the_record_is_released() {
        let mut hands = Recorder { state: Some(3), unanswered_reads: 3, ..Recorder::default() };
        let first = settle_held(&mut hands);
        assert_eq!((first, hands.state), (UNCHECKED, Some(2)));
        assert_eq!(settle_again(&mut hands, first, || false, settle_held), CHECKED);
        assert_eq!(hands.state, Some(2));
    }

    #[test]
    fn an_explorer_that_never_answers_or_ignores_every_set_ends_the_looks_with_the_record_kept() {
        let mut silent = Recorder { state: None, sets_ignored: usize::MAX, ..Recorder::default() };
        assert_eq!(settle_again(&mut silent, UNCHECKED, || false, |_| panic!("nothing answers")), UNCHECKED);
        assert_eq!(steps(&silent).iter().filter(|step| **step == "pause 1").count(), LOOKS);
        let mut deaf = Recorder { state: Some(3), sets_ignored: usize::MAX, ..Recorder::default() };
        let mut settles = 0;
        let counted = |hands: &mut Recorder| {
            settles += 1;
            settle_held(hands)
        };
        assert_eq!(settle_again(&mut deaf, UNCHECKED, || false, counted), UNCHECKED);
        assert_eq!(settles, SETTLES);
        assert!(!steps(&deaf).iter().any(|step| step.starts_with("release")));
    }

    #[test]
    fn any_other_settle_is_not_run_again() {
        for settled in [Settled::Nothing, CHECKED, Settled::HolderRuns, Settled::ShownOnly, Settled::Foreign] {
            let mut hands = Recorder::default();
            assert_eq!(settle_again(&mut hands, settled, || false, |_| panic!("settled already")), settled);
            assert!(hands.steps.is_empty());
        }
    }

    #[test]
    fn hexway_s_own_record_stands_only_while_it_keeps_the_hold() {
        let own = (7, 70);
        assert!(hold_stands(own, own, true, |_, _| false));
        assert!(!hold_stands(own, own, false, |_, _| true), "left by a give-back that did not land");
        assert!(hold_stands((9, 90), own, false, |id, started| (id, started) == (9, 90)));
        assert!(!hold_stands((7, 71), own, true, |_, _| false), "an id used again");
    }

    #[test]
    fn hexway_looks_each_two_seconds_a_bounded_number_of_times() {
        let mut due = GiveBackDue::begin(Duration::ZERO);
        let steps: Vec<DueStep> = (0..=62).map(|second| due.step(Duration::from_secs(second))).collect();
        let looks: Vec<usize> = (0..steps.len()).filter(|second| steps[*second] == DueStep::Look).collect();
        assert_eq!(looks, (1..=LOOKS).map(|look| look * 2).collect::<Vec<_>>());
        assert_eq!(steps[62], DueStep::GiveUp, "the record waits for the guardian, a take or a start");
    }

    #[test]
    fn hexway_gives_up_once_its_settles_missed() {
        let mut due = GiveBackDue::begin(Duration::ZERO);
        let mut now = Duration::ZERO;
        for _ in 0..SETTLES {
            now += Duration::from_secs(2);
            assert_eq!(due.step(now), DueStep::Look);
            now += Duration::from_secs(7);
            due.settle_missed(now);
            assert_eq!(due.step(now), DueStep::Wait, "counted from the settle's end");
        }
        assert_eq!(due.step(now + Duration::from_secs(2)), DueStep::GiveUp);
    }

    #[test]
    fn looks_end_when_the_record_is_left_to_another_and_go_on_while_another_has_it_in_hand() {
        let mut leaving = Recorder { state: Some(3), ..Recorder::default() };
        let mut looked = 0;
        let left = || {
            looked += 1;
            looked == 2
        };
        let settled = settle_again(&mut leaving, UNCHECKED, left, |_| panic!("asked before"));
        assert_eq!((settled, steps(&leaving)), (UNCHECKED, vec!["pause 1", "read"]), "asked during the look: no settle");
        let mut asked = Recorder { state: Some(3), ..Recorder::default() };
        assert_eq!(settle_again(&mut asked, UNCHECKED, || true, |_| panic!("asked before")), UNCHECKED);
        assert!(asked.steps.is_empty(), "asked during the settle: no wait either");
        let mut answers = [Settled::LockHeld, Settled::Nothing].into_iter();
        let mut waiting = Recorder::default();
        let settled = settle_again(&mut waiting, UNCHECKED, || false, |_| answers.next().expect("two looks"));
        assert_eq!(settled, CHECKED, "the one that had it released the record");
        let mut taken = Recorder::default();
        assert_eq!(settle_again(&mut taken, UNCHECKED, || false, |_| Settled::HolderRuns), Settled::HolderRuns);
    }
}
