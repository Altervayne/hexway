//! What a minimize or close asked of another process's window should lead to,
//! apart from any window. A request goes to a window still there, whether or
//! not it runs as administrator: only a refusal of every call is said, and only
//! after the calls were made. Windows can also drop a posted request without a
//! word (a window run as administrator), so each one is followed: the window
//! minimizing, going or hiding (a close), or another window of its process
//! coming up (a save prompt) answers it. A close already waiting is not sent
//! again. The window itself coming forward answers nothing: the
//! focus going back to it is Hexway's own doing. A minimize with no answer
//! after a second is said; a close is not, since an app may ask about unsaved
//! work inside its own window for as long as it likes, so only a window not
//! responding is said for it. A refused post is said on its own path.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::restore_check::RestoreChecks;
use crate::platform::{ForeignWindow, PostAnswer, PostedRequest, WindowChange};

/// How long a request may go without a sign that the window acted on it.
pub(in crate::app) const ANSWER_WAIT: Duration = Duration::from_secs(1);

/// What a window is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ArrangeAct {
    Minimize,
    Close,
}

/// Where a request goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ArrangeRoute {
    /// Nothing to do: the window is gone, or a close is already on its way.
    Drop,
    /// The request is sent whatever the probe found. `elevated` says the probe
    /// found a window run as administrator, which only picks what follows;
    /// `follow` that the window's own events answer the request.
    Send { elevated: bool, follow: bool },
}

/// Where `act` on a window goes: `alive` says the window is still there,
/// `accepts` that the probe's registered message got through, `closing` that a
/// close of it is already waiting for its answer (a second one under a save
/// prompt raises a second prompt). The probe never refuses a request: the
/// system messages a minimize or close uses may pass where it does not.
pub(in crate::app) fn arrange_route(alive: bool, accepts: bool, act: ArrangeAct, closing: bool) -> ArrangeRoute {
    if !alive || (act == ArrangeAct::Close && closing) {
        return ArrangeRoute::Drop;
    }
    let elevated = !accepts;
    ArrangeRoute::Send { elevated, follow: follows_request(act, elevated) }
}

/// Whether a request sent is followed by the window's own events: not a
/// minimize of a window run as administrator, which its look judges instead
/// (`RestoreChecks`), so one miss is not said twice.
fn follows_request(act: ArrangeAct, elevated: bool) -> bool {
    !(elevated && act == ArrangeAct::Minimize)
}

/// What the arranger's answer to a posted request leaves to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum PostedNext {
    /// Nothing more.
    Nothing,
    /// Every call was refused: say so plainly.
    Report,
    /// Look at the window shortly; `fallback` says the show-minimized already
    /// ran.
    Watch { fallback: bool },
}

impl PostedNext {
    /// Whether the window is remembered as refusing Hexway, so its menus say
    /// so and its close row is withdrawn: only when every call was refused.
    pub(in crate::app) fn marks_refused(self) -> bool {
        self == PostedNext::Report
    }
}

/// Whether `window` still gets its normal rows: it is not among `refused`.
pub(in crate::app) fn is_closable(refused: &[ForeignWindow], window: ForeignWindow) -> bool {
    !refused.contains(&window)
}

/// Remember `window` among the `refused`, once.
pub(in crate::app) fn mark_refused(refused: &mut Vec<ForeignWindow>, window: ForeignWindow) {
    if is_closable(refused, window) {
        refused.push(window);
    }
}

/// What `answer` to `act` on a window (`elevated` or not) leads to: only a
/// refusal of every call is said, and only a minimize that went (taken, or
/// failed for a reason that is not a refusal) for a window run as
/// administrator is looked at, since Windows may take it and drop it unseen.
/// A close that failed for another reason is left to its follow-up.
pub(in crate::app) fn posted_next(act: ArrangeAct, elevated: bool, answer: PostAnswer) -> PostedNext {
    match (answer.request, act) {
        (PostedRequest::Refused, _) => PostedNext::Report,
        (PostedRequest::Posted | PostedRequest::Failed, ArrangeAct::Minimize) if elevated => {
            PostedNext::Watch { fallback: answer.fallback }
        }
        (PostedRequest::Posted | PostedRequest::Failed | PostedRequest::Gone, _) => PostedNext::Nothing,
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
    /// Minimized windows run as administrator that a click asked to come back,
    /// each looked at again shortly.
    pub(in crate::app) restores: RestoreChecks,
}

impl RequestFollowUp {
    /// `act` went to `window` at `now`.
    pub(in crate::app) fn sent(&mut self, window: ForeignWindow, act: ArrangeAct, now: Instant) {
        self.waiting.retain(|(waiting, ..)| *waiting != window);
        self.waiting.push((window, act, now));
    }

    /// Whether `act` went to `window` and is still waiting for its answer.
    pub(in crate::app) fn is_pending(&self, window: ForeignWindow, act: ArrangeAct) -> bool {
        self.waiting.iter().any(|(waiting, pending, _)| *waiting == window && *pending == act)
    }

    /// `window`'s request is answered some other way (said refused): stop
    /// waiting for it.
    pub(in crate::app) fn forget(&mut self, window: ForeignWindow) {
        self.waiting.retain(|(waiting, ..)| *waiting != window);
    }

    /// The window with `bits`, of `process_id` when it could be read, had
    /// `change`, and is now `hidden` or not: the requests it answers are done.
    /// A window hidden after a close was accepted counts as closed (an app
    /// that closes to its tray).
    pub(in crate::app) fn saw(
        &mut self,
        bits: isize,
        process_id: Option<u32>,
        change: WindowChange,
        hidden: bool,
    ) {
        self.waiting.retain(|(window, act, _)| {
            let own = window.bits() == bits;
            let answered = match act {
                ArrangeAct::Minimize => {
                    own && (change.contains(WindowChange::MINIMIZED)
                        || change.contains(WindowChange::DESTROYED))
                }
                ArrangeAct::Close => {
                    (own && (hidden || change.contains(WindowChange::DESTROYED)))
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
        ANSWER_WAIT, ArrangeAct, ArrangeRoute, PostedNext, RequestFollowUp, Unanswered, arrange_route, is_closable,
        mark_refused, posted_next, unanswered_notice,
    };
    use crate::platform::{ForeignWindow, PostAnswer, PostedRequest, WindowChange};
    use std::time::{Duration, Instant};

    fn answer(request: PostedRequest, fallback: bool) -> PostAnswer {
        PostAnswer { request, fallback }
    }

    const MINIMIZE: ArrangeAct = ArrangeAct::Minimize;
    const CLOSE: ArrangeAct = ArrangeAct::Close;

    #[test]
    fn a_live_window_is_always_sent_a_request_and_the_probe_only_marks_it() {
        for act in [MINIMIZE, CLOSE] {
            assert_eq!(arrange_route(false, true, act, false), ArrangeRoute::Drop);
            assert_eq!(arrange_route(false, false, act, false), ArrangeRoute::Drop);
        }
        assert_eq!(
            arrange_route(true, false, CLOSE, false),
            ArrangeRoute::Send { elevated: true, follow: true }
        );
        assert_eq!(
            arrange_route(true, true, CLOSE, false),
            ArrangeRoute::Send { elevated: false, follow: true }
        );
        assert_eq!(
            arrange_route(true, true, MINIMIZE, false),
            ArrangeRoute::Send { elevated: false, follow: true }
        );
    }

    #[test]
    fn a_minimize_of_an_elevated_window_is_judged_by_its_look_not_followed() {
        assert_eq!(
            arrange_route(true, false, MINIMIZE, false),
            ArrangeRoute::Send { elevated: true, follow: false }
        );
    }

    #[test]
    fn a_close_already_waiting_is_not_sent_again_whoever_the_window_is() {
        for accepts in [false, true] {
            assert_eq!(arrange_route(true, accepts, CLOSE, true), ArrangeRoute::Drop);
        }
        assert_ne!(arrange_route(true, true, MINIMIZE, true), ArrangeRoute::Drop, "only a close is held back");
    }

    #[test]
    fn a_close_waits_until_its_window_answers_it_or_it_is_forgotten() {
        let (start, window) = (Instant::now(), ForeignWindow::for_test(5, 40));
        let mut follow = RequestFollowUp::default();
        assert!(!follow.is_pending(window, CLOSE));
        follow.sent(window, CLOSE, start);
        assert!(follow.is_pending(window, CLOSE));
        assert!(!follow.is_pending(window, MINIMIZE), "another act");
        assert!(!follow.is_pending(ForeignWindow::for_test(6, 40), CLOSE), "another window");
        follow.forget(window);
        assert!(!follow.is_pending(window, CLOSE));
        assert_eq!(follow.next_due(), None, "no not-responding line follows a refusal said");
        follow.sent(window, CLOSE, start);
        follow.saw(5, None, WindowChange::DESTROYED, false);
        assert!(!follow.is_pending(window, CLOSE), "answered");
    }

    #[test]
    fn a_minimize_taken_or_failed_for_an_elevated_window_is_watched_with_whether_the_fallback_ran() {
        for request in [PostedRequest::Posted, PostedRequest::Failed] {
            for fallback in [false, true] {
                assert_eq!(
                    posted_next(MINIMIZE, true, answer(request, fallback)),
                    PostedNext::Watch { fallback },
                    "{request:?}"
                );
            }
        }
    }

    #[test]
    fn a_request_other_than_an_elevated_minimize_that_went_leaves_nothing() {
        for request in [PostedRequest::Posted, PostedRequest::Failed] {
            let went = answer(request, false);
            assert_eq!(posted_next(MINIMIZE, false, went), PostedNext::Nothing, "{request:?}");
            assert_eq!(posted_next(CLOSE, true, went), PostedNext::Nothing, "{request:?}");
            assert_eq!(posted_next(CLOSE, false, answer(request, true)), PostedNext::Nothing, "{request:?}");
        }
    }

    #[test]
    fn only_a_request_every_call_of_which_was_refused_is_reported_and_marks_the_window() {
        for act in [MINIMIZE, CLOSE] {
            for elevated in [false, true] {
                let refused = answer(PostedRequest::Refused, true);
                assert_eq!(posted_next(act, elevated, refused), PostedNext::Report);
                let gone = answer(PostedRequest::Gone, false);
                assert_eq!(posted_next(act, elevated, gone), PostedNext::Nothing);
            }
        }
        assert!(PostedNext::Report.marks_refused());
        assert!(!PostedNext::Nothing.marks_refused());
        assert!(!PostedNext::Watch { fallback: true }.marks_refused());
    }

    #[test]
    fn a_window_keeps_its_close_row_until_a_report_marks_it() {
        let window = ForeignWindow::for_test(5, 40);
        let mut refused = Vec::new();
        for next in [PostedNext::Nothing, PostedNext::Watch { fallback: false }] {
            if next.marks_refused() {
                mark_refused(&mut refused, window);
            }
            assert!(is_closable(&refused, window), "{next:?}");
        }
        let report = PostedNext::Report;
        if report.marks_refused() {
            mark_refused(&mut refused, window);
            mark_refused(&mut refused, window);
        }
        assert!(!is_closable(&refused, window));
        assert_eq!(refused, [window], "remembered once");
        assert!(is_closable(&refused, ForeignWindow::for_test(6, 41)), "another window is unaffected");
    }

    #[test]
    fn a_close_is_answered_by_its_window_hiding_but_a_minimize_is_not() {
        let (start, window) = (Instant::now(), ForeignWindow::for_test(5, 40));
        let mut follow = RequestFollowUp::default();
        follow.sent(window, CLOSE, start);
        follow.saw(6, Some(41), WindowChange::REDRAWN, true);
        assert!(follow.is_pending(window, CLOSE), "another window hiding says nothing");
        follow.saw(5, Some(40), WindowChange::REDRAWN, false);
        assert!(follow.is_pending(window, CLOSE), "still shown");
        follow.saw(5, Some(40), WindowChange::REDRAWN, true);
        assert!(!follow.is_pending(window, CLOSE), "hidden counts as closed");
        follow.sent(window, MINIMIZE, start);
        follow.saw(5, Some(40), WindowChange::REDRAWN, true);
        assert!(follow.is_pending(window, MINIMIZE));
    }

    #[test]
    fn a_minimize_is_answered_by_its_window_minimizing_or_going() {
        let start = Instant::now();
        let window = ForeignWindow::for_test(5, 40);
        let mut follow = RequestFollowUp::default();
        follow.sent(window, ArrangeAct::Minimize, start);
        follow.saw(5, Some(40), WindowChange::REDRAWN, false);
        follow.saw(6, Some(40), WindowChange::MINIMIZED, false);
        assert_eq!(follow.next_due(), Some(start + ANSWER_WAIT));
        follow.saw(5, Some(40), WindowChange::MINIMIZED, false);
        assert!(follow.overdue(start + ANSWER_WAIT).is_empty());
        follow.sent(window, ArrangeAct::Minimize, start);
        follow.saw(5, None, WindowChange::DESTROYED, false);
        assert_eq!(follow.next_due(), None);
    }

    #[test]
    fn a_close_is_answered_by_its_window_going_or_its_process_asking() {
        let start = Instant::now();
        let window = ForeignWindow::for_test(5, 40);
        let mut follow = RequestFollowUp::default();
        follow.sent(window, ArrangeAct::Close, start);
        follow.saw(8, Some(41), WindowChange::ACTIVATED, false);
        assert!(follow.next_due().is_some(), "another process's window");
        follow.saw(5, Some(40), WindowChange::ACTIVATED, false);
        assert!(follow.next_due().is_some(), "the focus going back to it");
        follow.saw(8, Some(40), WindowChange::ACTIVATED, false);
        assert_eq!(follow.next_due(), None, "its save prompt");
        follow.sent(window, ArrangeAct::Close, start);
        follow.saw(5, None, WindowChange::DESTROYED, false);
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
        follow.saw(8, Some(40), WindowChange::ACTIVATED, false);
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
}
