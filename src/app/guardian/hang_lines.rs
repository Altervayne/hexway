//! The lines a guardian leaves about a hang of the Hexway it watches: found
//! and asked about, spared, answered and over.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::hang_judge::{ASK_AGAIN_AFTER, Choice, HungThread, Spared};

/// The token a line names `thread` by.
pub(in crate::app) fn thread_token(thread: HungThread) -> &'static str {
    match thread {
        HungThread::Ui => "ui",
        HungThread::Tray => "tray",
    }
}

/// The line left when Hexway is found hung on `thread` and asked about, at
/// `at`, in seconds since 1970 UTC, with Explorer's age and how long ago
/// Hexway marked its work.
pub(in crate::app) fn asked_line(
    thread: HungThread,
    explorer_age: Option<Duration>,
    work_age: Option<Duration>,
    at: i64,
) -> String {
    let thread = thread_token(thread);
    let seconds = |age: Option<Duration>| age.map_or_else(|| "none".to_owned(), |age| format!("{}s", age.as_secs()));
    let (explorer, work) = (seconds(explorer_age), seconds(work_age));
    format!(
        "hexway: guardian: Hexway is not responding (thread={thread} explorer_age={explorer} work_age={work}), \
         so the person is asked whether to end it (unix time {at})"
    )
}

/// The line left for the person's `choice`, at `at`.
pub(in crate::app) fn choice_line(choice: Choice, at: i64) -> String {
    match choice {
        Choice::End => format!("hexway: guardian: the person chose End, so Hexway is ended (unix time {at})"),
        Choice::Wait => format!(
            "hexway: guardian: the person chose Wait; asked again in {} s if Hexway still does not respond (unix time {at})",
            ASK_AGAIN_AFTER.as_secs()
        ),
    }
}

/// The line left when Hexway responds again while asked about, at `at`.
pub(in crate::app) fn responds_line(at: i64) -> String {
    format!("hexway: guardian: Hexway responds again, so the question is closed (unix time {at})")
}

/// The line left when Hexway could not be ended, at `at`.
pub(in crate::app) fn end_failed_line(at: i64) -> String {
    format!("hexway: guardian: Hexway could not be ended; it is asked about again if it still does not respond (unix time {at})")
}

/// The line left when the question could not be shown, at `at`.
pub(in crate::app) fn unasked_line(at: i64) -> String {
    format!("hexway: guardian: the question about Hexway not responding could not be shown (unix time {at})")
}

/// The line left when Hexway is found hung on `thread` and spared for `why`,
/// so the person is not asked yet, at `at`.
pub(in crate::app) fn spared_line(thread: HungThread, why: Spared, at: i64) -> String {
    let thread = thread_token(thread);
    match why {
        Spared::ExplorerStarting => format!(
            "hexway: guardian: Hexway is not responding (thread={thread}) while Explorer has just started, so the person is not asked yet (unix time {at})"
        ),
        Spared::AtWork => format!(
            "hexway: guardian: Hexway is not responding (thread={thread}) while it starts, takes the taskbar or gives it back, so the person is not asked yet (unix time {at})"
        ),
    }
}
