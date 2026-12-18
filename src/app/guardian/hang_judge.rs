//! Whether the Hexway a guardian watches stopped responding, and when to
//! ask the person about it, from a look at its two threads every
//! `LOOK_EVERY`: the UI thread and the tray thread. Windows reads a thread
//! hung only once it took no message for a while and is not waiting for
//! one, so a thread idle in its message wait never reads hung. Hexway is
//! hung once one thread read hung at every look for `HUNG_FOR`; a gap
//! between looks over `GAP_LIMIT`, a sleep or a suspend, starts that count
//! again. The person is then asked whether to end it, but not about the UI
//! thread while Explorer has just started, since Hexway's calls into
//! Explorer's taskbar wait on it then: it is asked once Explorer is older
//! than `EXPLORER_STARTING` and the UI thread is still hung. Explorer's own
//! taskbar window reading hung excuses nothing: a truly hung Hexway can
//! hang it too.
//! Wait asks again after `ASK_AGAIN_AFTER` of the same hang, and the
//! question closes once every thread responds again. A guardian that never
//! asks only says the hang. Pure, on a clock the caller hands in, with the
//! lines it leaves.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::app::takeover::{WayBack, explorer_starting};
use crate::platform::ExplorerLook;

/// How often the guardian looks at Hexway's threads.
pub(in crate::app) const LOOK_EVERY: Duration = Duration::from_secs(1);
/// How long a thread reads hung at every look before Hexway counts as hung.
/// Windows reads a thread hung only after 5 s without a message, so the
/// person is asked about 7 s into a hang: a taskbar frozen much longer than
/// that is one people reboot over.
pub(in crate::app) const HUNG_FOR: Duration = Duration::from_secs(2);
/// A gap between looks longer than this is a sleep or a suspend.
pub(in crate::app) const GAP_LIMIT: Duration = Duration::from_secs(4);
/// How long after Wait the same hang is asked about again.
pub(in crate::app) const ASK_AGAIN_AFTER: Duration = Duration::from_secs(60);

/// A thread of Hexway's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum HungThread {
    Ui,
    Tray,
}

/// One look: whether each thread reads hung, `None` when its window was
/// not found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct ThreadLooks {
    pub(in crate::app) ui: Option<bool>,
    pub(in crate::app) tray: Option<bool>,
    /// Explorer has just started: a UI thread hung meanwhile can be
    /// waiting on Explorer's taskbar.
    pub(in crate::app) explorer_busy: bool,
}

/// What the guardian does after a look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum HangStep {
    Nothing,
    /// Hexway is hung on `thread`: ask whether to end it.
    Ask(HungThread),
    /// Hexway is hung on `thread`, and this guardian never asks: say it.
    Hung(HungThread),
    /// Every thread responds again: close the question when `asked`.
    Responds { asked: bool },
    /// The UI thread is hung while Explorer has just started: not asked
    /// about yet.
    /// Once per hang.
    ExplorerBusy,
}

/// What the person chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Choice {
    End,
    Wait,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Watching,
    Asking,
    /// Hung and not asked: asked again at `ask_at`, never when `None`.
    Waiting { ask_at: Option<Duration> },
    /// The person chose End: Hexway's end is awaited.
    Ending,
}

/// The guardian's judge of a hang, every time `at` counted from one origin.
#[derive(Debug)]
pub(in crate::app) struct HangJudge {
    asks: bool,
    phase: Phase,
    last_look: Option<Duration>,
    ui_since: Option<Duration>,
    tray_since: Option<Duration>,
    /// This hang of the UI thread was excused as Explorer's.
    excused: bool,
}

/// Whether Explorer is busy as `look` found it: it started within
/// `EXPLORER_STARTING`. No Explorer, or an age unread, is not busy.
pub(in crate::app) fn explorer_busy(look: Option<ExplorerLook>) -> bool {
    look.is_some_and(|look| explorer_starting(look.age))
}

/// Since when a thread reads hung after a look that read `hung`, from the
/// count `since` before it; a `gap` starts the count again.
fn hung_since(since: Option<Duration>, hung: Option<bool>, at: Duration, gap: bool) -> Option<Duration> {
    match hung {
        Some(true) if gap => Some(at),
        Some(true) => since.or(Some(at)),
        _ => None,
    }
}

impl HangJudge {
    /// A judge that asks the person when `asks`, else only says the hang.
    pub(in crate::app) fn new(asks: bool) -> HangJudge {
        HangJudge { asks, phase: Phase::Watching, last_look: None, ui_since: None, tray_since: None, excused: false }
    }

    /// Take the look `looks` made at `at`.
    pub(in crate::app) fn look(&mut self, at: Duration, looks: ThreadLooks) -> HangStep {
        if self.phase == Phase::Ending {
            return HangStep::Nothing;
        }
        let gap = self.last_look.is_some_and(|last| at.saturating_sub(last) > GAP_LIMIT);
        self.last_look = Some(at);
        self.ui_since = hung_since(self.ui_since, looks.ui, at, gap);
        self.tray_since = hung_since(self.tray_since, looks.tray, at, gap);
        let responds = self.ui_since.is_none() && self.tray_since.is_none();
        self.excused &= self.ui_since.is_some();
        let hung_for = |since: Option<Duration>| since.is_some_and(|since| at.saturating_sub(since) >= HUNG_FOR);
        let ui_busy = hung_for(self.ui_since) && looks.explorer_busy;
        let hung = if hung_for(self.ui_since) && !ui_busy {
            Some(HungThread::Ui)
        } else if hung_for(self.tray_since) {
            Some(HungThread::Tray)
        } else {
            None
        };
        match (self.phase, hung) {
            (Phase::Watching, Some(thread)) if self.asks => {
                self.phase = Phase::Asking;
                HangStep::Ask(thread)
            }
            (Phase::Watching, Some(thread)) => {
                self.phase = Phase::Waiting { ask_at: None };
                HangStep::Hung(thread)
            }
            (Phase::Asking | Phase::Waiting { .. }, _) if responds => {
                let asked = self.phase == Phase::Asking;
                self.phase = Phase::Watching;
                HangStep::Responds { asked }
            }
            (Phase::Waiting { ask_at: Some(ask_at) }, Some(thread)) if at >= ask_at => {
                self.phase = Phase::Asking;
                HangStep::Ask(thread)
            }
            (Phase::Watching, None) if ui_busy && !std::mem::replace(&mut self.excused, true) => HangStep::ExplorerBusy,
            _ => HangStep::Nothing,
        }
    }

    /// Take the person's `choice` at `at`. Returns it while the question
    /// stands, `None` for an answer that came after it closed.
    pub(in crate::app) fn answer(&mut self, at: Duration, choice: Choice) -> Option<Choice> {
        if self.phase != Phase::Asking {
            return None;
        }
        self.phase = match choice {
            Choice::End => Phase::Ending,
            Choice::Wait => Phase::Waiting { ask_at: Some(at + ASK_AGAIN_AFTER) },
        };
        Some(choice)
    }

    /// Hexway could not be ended at `at`: it is asked about again later.
    pub(in crate::app) fn end_failed(&mut self, at: Duration) {
        if self.phase == Phase::Ending {
            self.phase = Phase::Waiting { ask_at: Some(at + ASK_AGAIN_AFTER) };
        }
    }

    /// Whether the question is shown.
    #[cfg(test)]
    pub(in crate::app) fn asking(&self) -> bool {
        self.phase == Phase::Asking
    }

    /// Whether the looks go on: not once Hexway's end is awaited.
    pub(in crate::app) fn looks(&self) -> bool {
        self.phase != Phase::Ending
    }

    /// How the hold ended once Hexway has: a hang when the person ended it.
    pub(in crate::app) fn way_back(&self) -> WayBack {
        if self.phase == Phase::Ending { WayBack::Hang } else { WayBack::Guardian }
    }
}

/// The token a line names `thread` by.
pub(in crate::app) fn thread_token(thread: HungThread) -> &'static str {
    match thread {
        HungThread::Ui => "ui",
        HungThread::Tray => "tray",
    }
}

/// The line left when Hexway is found hung on `thread` and asked about, at
/// `at`, in seconds since 1970 UTC.
pub(in crate::app) fn asked_line(thread: HungThread, at: i64) -> String {
    let thread = thread_token(thread);
    format!("hexway: guardian: Hexway is not responding (thread={thread}), so the person is asked whether to end it (unix time {at})")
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

/// The line left when Hexway's UI thread is found hung while Explorer has
/// just started, so the person is not asked yet, at `at`.
pub(in crate::app) fn explorer_busy_line(at: i64) -> String {
    format!(
        "hexway: guardian: Hexway is not responding (thread=ui) while Explorer has just started, so the person is not asked yet (unix time {at})"
    )
}
