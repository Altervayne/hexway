//! What a minimize or close asked of another process's window should lead to,
//! apart from any window. A request goes only to a window still there that
//! takes Hexway's messages. Windows can also drop a posted request without a
//! word (a window run as administrator), so each one is followed: the window
//! minimizing, going, or another window of its process coming up (a save
//! prompt) answers it. The window itself coming forward answers nothing: the
//! focus going back to it is Hexway's own doing. A minimize with no answer
//! after a second is said; a close is not, since an app may ask about unsaved
//! work inside its own window for as long as it likes, so only a window not
//! responding is said for it. A refused post is said on its own path.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::platform::{ForeignWindow, WindowChange};

/// How long a request may go without a sign that the window acted on it.
pub(in crate::app) const ANSWER_WAIT: Duration = Duration::from_secs(1);

/// What a window is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ArrangeAct {
    Minimize,
    Close,
}

impl ArrangeAct {
    pub(in crate::app) fn verb(self) -> &'static str {
        match self {
            ArrangeAct::Minimize => "minimize",
            ArrangeAct::Close => "close",
        }
    }
}

/// Where a request goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ArrangeRoute {
    /// The window is gone: nothing to do.
    Drop,
    /// The window refuses Hexway's messages: say so, send nothing.
    Refused,
    Send,
}

/// Where a request to a window goes: `alive` says the window is still there,
/// `accepts` that it takes Hexway's messages.
pub(in crate::app) fn arrange_route(alive: bool, accepts: bool) -> ArrangeRoute {
    match (alive, accepts) {
        (false, _) => ArrangeRoute::Drop,
        (true, false) => ArrangeRoute::Refused,
        (true, true) => ArrangeRoute::Send,
    }
}

/// What is said of a request with no answer in time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Unanswered {
    /// The window is not responding: it acts once it recovers.
    NotResponding,
    /// The window may have dropped it unseen, as one run as administrator
    /// does.
    MaybeAdministrator,
}

/// What is said of `act` left unanswered by a window that is `hung` or not.
pub(in crate::app) fn unanswered_notice(act: ArrangeAct, hung: bool) -> Option<Unanswered> {
    match (act, hung) {
        (_, true) => Some(Unanswered::NotResponding),
        (ArrangeAct::Minimize, false) => Some(Unanswered::MaybeAdministrator),
        (ArrangeAct::Close, false) => None,
    }
}

/// The requests sent and not yet answered.
#[derive(Clone, Debug, Default)]
pub(in crate::app) struct RequestFollowUp {
    waiting: Vec<(ForeignWindow, ArrangeAct, Instant)>,
}

impl RequestFollowUp {
    /// `act` went to `window` at `now`.
    pub(in crate::app) fn sent(&mut self, window: ForeignWindow, act: ArrangeAct, now: Instant) {
        self.waiting.retain(|(waiting, ..)| *waiting != window);
        self.waiting.push((window, act, now));
    }

    /// The window with `bits`, of `process_id` when it could be read, had
    /// `change`: the requests it answers are done.
    pub(in crate::app) fn saw(
        &mut self,
        bits: isize,
        process_id: Option<u32>,
        change: WindowChange,
    ) {
        self.waiting.retain(|(window, act, _)| {
            let own = window.bits() == bits;
            let answered = match act {
                ArrangeAct::Minimize => {
                    own && (change.contains(WindowChange::MINIMIZED)
                        || change.contains(WindowChange::DESTROYED))
                }
                ArrangeAct::Close => {
                    (own && change.contains(WindowChange::DESTROYED))
                        || (!own
                            && process_id == Some(window.process_id())
                            && (change.contains(WindowChange::CREATED)
                                || change.contains(WindowChange::ACTIVATED)))
                }
            };
            !answered
        });
    }

    /// The requests with no answer by `now`, taken out.
    pub(in crate::app) fn overdue(&mut self, now: Instant) -> Vec<(ForeignWindow, ArrangeAct)> {
        let mut overdue = Vec::new();
        self.waiting.retain(|(window, act, sent)| {
            let late = now.saturating_duration_since(*sent) >= ANSWER_WAIT;
            if late {
                overdue.push((*window, *act));
            }
            !late
        });
        overdue
    }

    /// When the oldest request runs out of time.
    pub(in crate::app) fn next_due(&self) -> Option<Instant> {
        self.waiting
            .iter()
            .map(|(_, _, sent)| *sent + ANSWER_WAIT)
            .min()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ANSWER_WAIT, ArrangeAct, ArrangeRoute, RequestFollowUp, Unanswered, arrange_route,
        unanswered_notice,
    };
    use crate::platform::{ForeignWindow, WindowChange};
    use std::time::{Duration, Instant};

    #[test]
    fn only_a_live_window_that_takes_messages_is_sent_a_request() {
        assert_eq!(arrange_route(false, true), ArrangeRoute::Drop);
        assert_eq!(arrange_route(false, false), ArrangeRoute::Drop);
        assert_eq!(arrange_route(true, false), ArrangeRoute::Refused);
        assert_eq!(arrange_route(true, true), ArrangeRoute::Send);
    }

    #[test]
    fn a_minimize_is_answered_by_its_window_minimizing_or_going() {
        let start = Instant::now();
        let window = ForeignWindow::for_test(5, 40);
        let mut follow = RequestFollowUp::default();
        follow.sent(window, ArrangeAct::Minimize, start);
        follow.saw(5, Some(40), WindowChange::REDRAWN);
        follow.saw(6, Some(40), WindowChange::MINIMIZED);
        assert_eq!(follow.next_due(), Some(start + ANSWER_WAIT));
        follow.saw(5, Some(40), WindowChange::MINIMIZED);
        assert!(follow.overdue(start + ANSWER_WAIT).is_empty());
        follow.sent(window, ArrangeAct::Minimize, start);
        follow.saw(5, None, WindowChange::DESTROYED);
        assert_eq!(follow.next_due(), None);
    }

    #[test]
    fn a_close_is_answered_by_its_window_going_or_its_process_asking() {
        let start = Instant::now();
        let window = ForeignWindow::for_test(5, 40);
        let mut follow = RequestFollowUp::default();
        follow.sent(window, ArrangeAct::Close, start);
        follow.saw(8, Some(41), WindowChange::ACTIVATED);
        assert!(follow.next_due().is_some(), "another process's window");
        follow.saw(5, Some(40), WindowChange::ACTIVATED);
        assert!(follow.next_due().is_some(), "the focus going back to it");
        follow.saw(8, Some(40), WindowChange::ACTIVATED);
        assert_eq!(follow.next_due(), None, "its save prompt");
        follow.sent(window, ArrangeAct::Close, start);
        follow.saw(5, None, WindowChange::DESTROYED);
        assert_eq!(follow.next_due(), None);
    }

    #[test]
    fn a_request_with_no_answer_is_overdue_after_the_wait_and_said_once() {
        let start = Instant::now();
        let window = ForeignWindow::for_test(5, 40);
        let mut follow = RequestFollowUp::default();
        follow.sent(window, ArrangeAct::Close, start);
        assert!(
            follow
                .overdue(start + Duration::from_millis(900))
                .is_empty()
        );
        assert_eq!(
            follow.overdue(start + ANSWER_WAIT),
            [(window, ArrangeAct::Close)]
        );
        assert!(follow.overdue(start + ANSWER_WAIT * 2).is_empty());
    }

    #[test]
    fn a_close_its_app_answers_with_a_prompt_or_not_at_all_is_never_said() {
        let start = Instant::now();
        let window = ForeignWindow::for_test(5, 40);
        let mut follow = RequestFollowUp::default();
        follow.sent(window, ArrangeAct::Close, start);
        follow.saw(8, Some(40), WindowChange::ACTIVATED);
        assert!(
            follow.overdue(start + ANSWER_WAIT).is_empty(),
            "its save prompt"
        );
        follow.sent(window, ArrangeAct::Close, start);
        let silent = follow.overdue(start + ANSWER_WAIT);
        assert_eq!(silent, [(window, ArrangeAct::Close)]);
        assert_eq!(unanswered_notice(ArrangeAct::Close, false), None);
    }

    #[test]
    fn an_unanswered_minimize_is_said_and_a_hung_window_is_said_as_such() {
        assert_eq!(
            unanswered_notice(ArrangeAct::Minimize, false),
            Some(Unanswered::MaybeAdministrator)
        );
        assert_eq!(
            unanswered_notice(ArrangeAct::Minimize, true),
            Some(Unanswered::NotResponding)
        );
        assert_eq!(
            unanswered_notice(ArrangeAct::Close, true),
            Some(Unanswered::NotResponding)
        );
    }

    #[test]
    fn a_close_to_a_window_that_refuses_messages_is_said_at_once() {
        assert_eq!(arrange_route(true, false), ArrangeRoute::Refused);
    }
}
