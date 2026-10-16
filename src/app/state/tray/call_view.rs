//! The calls on the UI thread: what is kept beside the window model to follow
//! them (the generations breaths take, and when the apps last began answering
//! an ask), followed at every refresh of the window lists from the newest
//! badge book. A book from a new take of the role, or of a new round of asks,
//! opens a spell in which the calls that begin are answers and hold still,
//! and keeps every open call for its app to send again. A refresh follows the
//! calls before the lists are made and counts every breath handed once they
//! are; giving the role back forgets the progress calls before the lists are
//! made again; the end of a calm names the calls it held that still show.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use crate::app::quiet::Calm;
use crate::app::windows::badge_rules::badge_of;
use crate::app::windows::calls::{ANSWERS_FOR, CallMoment};
use crate::platform::{Foreground, ForeignWindow, foreground};

/// What the UI thread keeps to follow the calls.
#[derive(Default)]
pub(in crate::app::state) struct CallLedger {
    /// The generation the last breath took.
    breaths: u64,
    /// The take of the role and the round of asks of the last book.
    round: (u64, u32),
    /// When a book of a new take or round came.
    answers_from: Option<u64>,
    origin: Option<Instant>,
}

impl CallLedger {
    /// Now, in milliseconds on the ledger's own clock.
    pub(in crate::app::state) fn now(&mut self) -> u64 {
        self.origin.get_or_insert_with(Instant::now).elapsed().as_millis() as u64
    }

    /// A book of the take and round `round` came at `now`: a new one opens
    /// the answers. Returns whether it is new.
    pub(in crate::app::state) fn note_round(&mut self, round: (u64, u32), now: u64) -> bool {
        let new = std::mem::replace(&mut self.round, round) != round;
        if new {
            self.answers_from = Some(now);
        }
        new
    }

    /// Whether a call that begins at `now` answers an ask.
    fn answering(&self, now: u64) -> bool {
        self.answers_from.is_some_and(|from| now.saturating_sub(from) < ANSWERS_FOR)
    }
}

/// The steps the calls rest on, apart from any window.
pub(in crate::app::state) trait CallSteps {
    /// Follow every window's calls from the newest book.
    fn follow_calls(&mut self);
    /// Make every bar's list and hand it over.
    fn show_lists(&mut self);
    /// Every breath handed went to the bars.
    fn hand_breaths(&mut self);
    /// Forget every progress call.
    fn forget_calls(&mut self);
    /// Let go of the book; returns whether any badge showed.
    fn give_back_book(&mut self) -> bool;
    /// The windows whose call came during the calm and still shows.
    fn calm_end_windows(&mut self) -> Vec<ForeignWindow>;
    /// Name `window` on the end line of the calm `ended`.
    fn name_on_end_line(&mut self, window: ForeignWindow, ended: Calm);
}

/// Make every bar's list again: the calls followed first, so the lists show
/// them, and every breath handed with them counted as handed.
pub(in crate::app::state) fn refresh_lists(steps: &mut impl CallSteps) {
    steps.follow_calls();
    steps.show_lists();
    steps.hand_breaths();
}

/// The role was given back: the progress calls go before the book, and the
/// lists are made again when a badge showed.
pub(in crate::app::state) fn give_back_calls(steps: &mut impl CallSteps) {
    steps.forget_calls();
    if steps.give_back_book() {
        refresh_lists(steps);
    }
}

/// The calm `ended`: each call it held that still shows is named.
pub(in crate::app::state) fn name_calls_at_calm_end(steps: &mut impl CallSteps, ended: Calm) {
    for window in steps.calm_end_windows() {
        steps.name_on_end_line(window, ended);
    }
}

impl CallSteps for AppState {
    fn follow_calls(&mut self) {
        let side = &mut self.tray.badges;
        let now = side.calls.now();
        let moment = CallMoment {
            now,
            answering: side.calls.answering(now),
            calm: self.status.quiet.calm.is_on(),
            hexway_in_front: matches!(foreground(), Foreground::Hexway),
        };
        let records = &side.book.records;
        let state_of = |entry: &_| badge_of(entry, records).and_then(|record| record.progress).map(|progress| progress.state);
        self.windows.model.follow_calls(state_of, moment, &mut side.calls.breaths);
    }

    fn show_lists(&mut self) {
        self.follow_window_marks();
        self.show_window_lists();
    }

    fn hand_breaths(&mut self) {
        self.windows.model.hand_breaths();
    }

    fn forget_calls(&mut self) {
        self.windows.model.forget_calls();
    }

    fn give_back_book(&mut self) -> bool {
        self.tray.badges.give_back(&self.render_device)
    }

    fn calm_end_windows(&mut self) -> Vec<ForeignWindow> {
        self.windows.model.end_calm_calls()
    }

    fn name_on_end_line(&mut self, window: ForeignWindow, ended: Calm) {
        self.name_at_calm_end(window, ended);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ANSWERS_FOR, CallLedger, CallSteps, give_back_calls, name_calls_at_calm_end, refresh_lists};
    use crate::app::quiet::Calm;
    use crate::app::windows::calls::{CallMoment, group_call};
    use crate::app::windows::model::WindowModel;
    use crate::platform::{ForeignWindow, ProcessFacts, WindowFlags, WindowReading};
    use crate::tray::ProgressState;
    use crate::ui::CallShown;

    #[test]
    fn a_new_take_or_round_opens_the_answers_for_their_spell_and_the_same_one_does_not() {
        let mut ledger = CallLedger::default();
        assert!(!ledger.answering(0), "nothing asked yet");
        assert!(ledger.note_round((1, 0), 1_000));
        assert!(ledger.answering(1_000) && ledger.answering(1_000 + ANSWERS_FOR - 1));
        assert!(!ledger.answering(1_000 + ANSWERS_FOR));
        assert!(!ledger.note_round((1, 0), 50_000));
        assert!(!ledger.answering(50_000), "the same round: a new change, not an answer");
        assert!(ledger.note_round((1, 1), 60_000));
        assert!(ledger.answering(60_001), "a re-ask");
        assert!(ledger.note_round((2, 1), 90_000));
        assert!(ledger.answering(90_000), "a new take, whatever its round");
        assert_eq!(ANSWERS_FOR, 3_000);
    }

    /// A UI thread made of a real window model, one window behind another,
    /// and a book saying window 1's app is in error; it writes down each
    /// step and the call each list showed on window 1.
    struct Thread {
        model: WindowModel,
        failing: bool,
        breaths: u64,
        steps: Vec<&'static str>,
        shown: Vec<Option<CallShown>>,
        book_had_badges: bool,
        named: Vec<isize>,
    }

    impl Thread {
        fn new() -> Thread {
            let mut model = WindowModel::default();
            for bits in [1, 2] {
                let reading = WindowReading {
                    window: ForeignWindow::for_test(bits, 10 + bits as u32),
                    cloaked: false,
                    title: String::new(),
                    class_name: String::new(),
                    flags: WindowFlags::default(),
                    screen: None,
                };
                model.take_reading(reading, &mut |_| ProcessFacts::default());
            }
            model.came_forward(2);
            Thread { model, failing: true, breaths: 0, steps: Vec::new(), shown: Vec::new(), book_had_badges: true, named: Vec::new() }
        }
    }

    impl CallSteps for Thread {
        fn follow_calls(&mut self) {
            self.steps.push("follow");
            let failing = self.failing;
            let state_of = move |entry: &crate::app::windows::model::WindowEntry| (failing && entry.bits() == 1).then_some(ProgressState::Error);
            let moment = CallMoment { now: 0, calm: true, ..CallMoment::default() };
            self.model.follow_calls(state_of, moment, &mut self.breaths);
        }

        fn show_lists(&mut self) {
            self.steps.push("show");
            let entry = self.model.entry(1).expect("window 1");
            self.shown.push(group_call(&[entry], self.failing.then_some(ProgressState::Error)));
        }

        fn hand_breaths(&mut self) {
            self.steps.push("hand");
            self.model.hand_breaths();
        }

        fn forget_calls(&mut self) {
            self.steps.push("forget");
            self.model.forget_calls();
        }

        fn give_back_book(&mut self) -> bool {
            self.steps.push("give back");
            self.failing = false;
            self.book_had_badges
        }

        fn calm_end_windows(&mut self) -> Vec<ForeignWindow> {
            self.model.end_calm_calls()
        }

        fn name_on_end_line(&mut self, window: ForeignWindow, ended: Calm) {
            assert!(ended.is_on(), "named for the calm that ended");
            self.named.push(window.bits());
        }
    }

    #[test]
    fn a_refresh_follows_the_calls_before_the_lists_and_hands_each_breath_once() {
        let mut thread = Thread::new();
        refresh_lists(&mut thread);
        refresh_lists(&mut thread);
        assert_eq!(thread.steps, ["follow", "show", "hand", "follow", "show", "hand"]);
        let breaths: Vec<Option<u64>> = thread.shown.iter().map(|call| call.and_then(|call| call.breath)).collect();
        assert_eq!(breaths, [Some(1), None], "the first list carries the breath, the next one the still plate");
        assert!(thread.shown.iter().all(Option::is_some));
    }

    #[test]
    fn giving_the_role_back_forgets_the_calls_before_the_lists_are_made_again() {
        let mut thread = Thread::new();
        refresh_lists(&mut thread);
        thread.steps.clear();
        give_back_calls(&mut thread);
        assert_eq!(thread.steps, ["forget", "give back", "follow", "show", "hand"]);
        assert_eq!(thread.shown.last(), Some(&None));
        thread.failing = true;
        refresh_lists(&mut thread);
        assert_eq!(thread.shown.last().and_then(|call| call.map(|call| call.breath)), Some(Some(2)), "no flap held over");
        let mut quiet = Thread { book_had_badges: false, ..Thread::new() };
        give_back_calls(&mut quiet);
        assert_eq!(quiet.steps, ["forget", "give back"], "nothing showed: no lists to make");
    }

    #[test]
    fn the_end_of_a_calm_names_each_call_it_held_that_still_shows() {
        let mut thread = Thread::new();
        refresh_lists(&mut thread);
        name_calls_at_calm_end(&mut thread, Calm::Presenting);
        assert_eq!(thread.named, [1]);
        name_calls_at_calm_end(&mut thread, Calm::Presenting);
        assert_eq!(thread.named, [1], "named once");
    }
}
