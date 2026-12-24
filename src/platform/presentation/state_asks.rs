//! What is known of Windows' notification state, and what is still asked of
//! it. One question is under way at a time; every ask made meanwhile is one
//! more question after it. An answer that took over `TRUSTED_WITHIN` is
//! dropped: Windows waits that long only on a taskbar that does not answer,
//! and then says busy, whatever is in front. The question is then put once
//! more, as the taskbar may answer again by now, and only once for each ask:
//! one that stays frozen is not asked without end. Pure, on a clock the
//! caller hands in.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::UI::Shell::{QUERY_USER_NOTIFICATION_STATE, QUNS_PRESENTATION_MODE};

/// How long a caller that needs the state at once waits for it.
pub(super) const ANSWER_BOUND: Duration = Duration::from_millis(100);
/// The longest an answer may take and still be one.
pub(super) const TRUSTED_WITHIN: Duration = Duration::from_secs(1);
/// How long after its question an answer still stands for now.
pub(super) const FRESH_FOR: Duration = Duration::from_millis(250);

/// The questions and the last answer trusted.
pub(super) struct StateAsks {
    /// Someone asked since the last question began.
    waiting: bool,
    /// A question whose answer is dropped may still be put once more.
    again: bool,
    /// How many questions began.
    begun: u64,
    /// When the question under way began.
    under_way: Option<Instant>,
    /// The last answer trusted, and when its question began.
    last: Option<(QUERY_USER_NOTIFICATION_STATE, Instant)>,
}

impl StateAsks {
    pub(super) const fn new() -> StateAsks {
        StateAsks { waiting: false, again: false, begun: 0, under_way: None, last: None }
    }

    /// Ask for the state. Returns the number of the question that answers
    /// it, the next to begin: one begun before does not count for it.
    pub(super) fn ask(&mut self) -> u64 {
        self.waiting = true;
        self.again = true;
        self.begun + 1
    }

    /// Whether the question of that `number` has ended, answered or not.
    pub(super) fn has_ended(&self, number: u64) -> bool {
        self.begun > number || (self.begun == number && self.under_way.is_none())
    }

    /// Begin the question waiting at `now`. Returns whether there is one to
    /// make.
    pub(super) fn begin(&mut self, now: Instant) -> bool {
        if !self.waiting || self.under_way.is_some() {
            return false;
        }
        self.waiting = false;
        self.begun += 1;
        self.under_way = Some(now);
        true
    }

    /// The question under way ended at `now` with `answer`, kept only when
    /// trusted. Returns whether presenting began or ended by it.
    pub(super) fn end(&mut self, now: Instant, answer: Option<QUERY_USER_NOTIFICATION_STATE>) -> bool {
        let Some(began) = self.under_way.take() else {
            return false;
        };
        if now.duration_since(began) > TRUSTED_WITHIN {
            // An ask made meanwhile has its own question already.
            if !self.waiting {
                self.waiting = std::mem::take(&mut self.again);
            }
            return false;
        }
        let Some(state) = answer else {
            return false;
        };
        let before = self.last().is_some_and(presents);
        self.last = Some((state, began));
        before != presents(state)
    }

    /// The last answer trusted, however old.
    pub(super) fn last(&self) -> Option<QUERY_USER_NOTIFICATION_STATE> {
        self.last.map(|(state, _)| state)
    }

    /// The last answer trusted, while it still stands for `now`.
    pub(super) fn fresh(&self, now: Instant) -> Option<QUERY_USER_NOTIFICATION_STATE> {
        self.last.filter(|(_, began)| now.duration_since(*began) <= FRESH_FOR).map(|(state, _)| state)
    }

    /// Whether the question under way has gone unanswered for the whole
    /// bound at `now`: nobody waits on it any more.
    pub(super) fn is_late(&self, now: Instant) -> bool {
        self.under_way.is_some_and(|began| now.duration_since(began) >= ANSWER_BOUND)
    }
}

/// Whether `state` is Windows' presentation mode.
pub(super) fn presents(state: QUERY_USER_NOTIFICATION_STATE) -> bool {
    state == QUNS_PRESENTATION_MODE
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ANSWER_BOUND, FRESH_FOR, StateAsks, TRUSTED_WITHIN};
    use std::time::{Duration, Instant};
    use windows::Win32::UI::Shell::{
        QUNS_ACCEPTS_NOTIFICATIONS, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    };

    const SHORT: Duration = Duration::from_millis(5);

    #[test]
    fn asks_made_while_a_question_is_under_way_are_one_more_after_it() {
        let start = Instant::now();
        let mut asks = StateAsks::new();
        assert!(!asks.begin(start), "nobody asked");
        asks.ask();
        asks.ask();
        assert!(asks.begin(start));
        assert!(!asks.begin(start), "both were one question");
        (0..5).for_each(|_| {
            asks.ask();
        });
        assert!(!asks.begin(start), "one at a time");
        asks.end(start + SHORT, Some(QUNS_ACCEPTS_NOTIFICATIONS));
        assert!(asks.begin(start + SHORT), "the five are one more");
        asks.end(start + SHORT * 2, Some(QUNS_ACCEPTS_NOTIFICATIONS));
        assert!(!asks.begin(start + SHORT * 2));
    }

    #[test]
    fn a_dropped_answer_puts_the_question_once_more_for_each_ask_and_then_rests() {
        let start = Instant::now();
        let seven = Duration::from_secs(7);
        let mut asks = StateAsks::new();
        // Explorer thaws during the question put again.
        asks.ask();
        asks.begin(start);
        asks.end(start + seven, Some(QUNS_BUSY));
        assert!(asks.begin(start + seven), "nobody else asks for a minute");
        assert!(asks.end(start + seven + SHORT, Some(QUNS_PRESENTATION_MODE)), "heard at once");
        assert!(!asks.begin(start + seven + SHORT), "an answer ends it");
        // It stays frozen: asked twice, then no more.
        let frozen = start + Duration::from_secs(60);
        asks.ask();
        asks.begin(frozen);
        asks.end(frozen + seven, Some(QUNS_BUSY));
        assert!(asks.begin(frozen + seven));
        asks.end(frozen + seven * 2, None);
        assert!(!asks.begin(frozen + seven * 2), "no loop");
        // An ask made during a dropped question is that one more.
        asks.ask();
        asks.begin(frozen);
        asks.ask();
        asks.end(frozen + seven, Some(QUNS_BUSY));
        assert!(asks.begin(frozen + seven));
        asks.end(frozen + seven, Some(QUNS_BUSY));
        assert!(!asks.begin(frozen + seven), "one, not two");
    }

    #[test]
    fn an_ask_is_over_with_the_question_begun_after_it_answered_or_not() {
        let start = Instant::now();
        let mut asks = StateAsks::new();
        let first = asks.ask();
        assert!(!asks.has_ended(first));
        asks.begin(start);
        assert!(!asks.has_ended(first));
        let second = asks.ask();
        asks.end(start, None);
        assert!(asks.has_ended(first) && !asks.has_ended(second), "the one under way was not the second's");
        asks.begin(start);
        asks.end(start, None);
        assert!(asks.has_ended(second));
    }

    #[test]
    fn a_busy_that_took_over_a_second_changes_nothing() {
        let start = Instant::now();
        let mut asks = StateAsks::new();
        asks.ask();
        asks.begin(start);
        assert!(asks.end(start + SHORT, Some(QUNS_PRESENTATION_MODE)), "presenting began");
        asks.ask();
        let again = start + Duration::from_secs(60);
        asks.begin(again);
        assert!(!asks.end(again + Duration::from_secs(7), Some(QUNS_BUSY)), "Windows' own limit, no answer");
        assert_eq!(asks.last(), Some(QUNS_PRESENTATION_MODE), "what was known stands");
        assert_eq!(asks.fresh(again + Duration::from_secs(7)), None);
        asks.ask();
        asks.begin(again);
        assert!(asks.end(again + TRUSTED_WITHIN, Some(QUNS_BUSY)), "a second at most is an answer: presenting ended");
        assert_eq!(asks.last(), Some(QUNS_BUSY));
    }

    #[test]
    fn a_question_that_failed_leaves_what_was_known() {
        let start = Instant::now();
        let mut asks = StateAsks::new();
        asks.ask();
        asks.begin(start);
        assert!(!asks.end(start, None));
        assert_eq!(asks.last(), None);
        assert!(!asks.end(start, Some(QUNS_PRESENTATION_MODE)), "no question was under way");
        assert_eq!(asks.last(), None);
    }

    #[test]
    fn a_late_answer_does_not_stand_for_a_newer_ask_and_the_next_one_has_the_last_word() {
        let start = Instant::now();
        let mut asks = StateAsks::new();
        asks.ask();
        asks.begin(start);
        // A game starts and someone asks again, 800 ms into the question.
        let newer = start + Duration::from_millis(800);
        asks.ask();
        let ended = newer + SHORT;
        asks.end(ended, Some(QUNS_ACCEPTS_NOTIFICATIONS));
        assert_eq!(asks.last(), Some(QUNS_ACCEPTS_NOTIFICATIONS), "trusted for what it was asked");
        assert_eq!(asks.fresh(ended), None, "but no answer to the newer ask");
        assert!(asks.begin(ended), "which has its own question");
        asks.end(ended + SHORT, Some(QUNS_RUNNING_D3D_FULL_SCREEN));
        assert_eq!(asks.fresh(ended + SHORT), Some(QUNS_RUNNING_D3D_FULL_SCREEN));
        assert_eq!(asks.fresh(ended + FRESH_FOR + SHORT), None, "for a moment only");
    }

    #[test]
    fn a_question_is_late_once_the_whole_bound_passed_and_an_ended_one_never() {
        let start = Instant::now();
        let mut asks = StateAsks::new();
        assert!(!asks.is_late(start));
        asks.ask();
        asks.begin(start);
        assert!(!asks.is_late(start + ANSWER_BOUND - SHORT));
        assert!(asks.is_late(start + ANSWER_BOUND));
        asks.end(start + ANSWER_BOUND, None);
        assert!(!asks.is_late(start + ANSWER_BOUND * 9));
        assert!(ANSWER_BOUND < FRESH_FOR, "an answer waited for still stands as it lands");
    }

    #[test]
    fn only_presenting_begun_or_ended_is_news() {
        let start = Instant::now();
        let mut asks = StateAsks::new();
        let mut answer = |state| {
            asks.ask();
            asks.begin(start);
            asks.end(start, Some(state))
        };
        assert!(!answer(QUNS_ACCEPTS_NOTIFICATIONS), "not presenting is what stood before any answer");
        assert!(!answer(QUNS_BUSY));
        assert!(answer(QUNS_PRESENTATION_MODE));
        assert!(!answer(QUNS_PRESENTATION_MODE));
        assert!(answer(QUNS_RUNNING_D3D_FULL_SCREEN));
    }
}
