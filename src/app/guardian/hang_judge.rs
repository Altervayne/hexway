//! Whether the Hexway a guardian watches stopped responding, and when to
//! ask the person about it, from a look at its two threads every
//! `LOOK_EVERY`: the UI thread and the tray thread. Windows reads a thread
//! hung only once it took no message for a while and is not waiting for
//! one, so a thread idle in its message wait never reads hung. Hexway is
//! hung once one thread read hung at every look for `HUNG_FOR`; a gap
//! between looks over `GAP_LIMIT`, a sleep or a suspend, starts that count
//! again. The person is then asked whether to end it, but a silence is
//! spared for up to `SPARED_FOR` in two cases where Hexway may only be
//! waiting on Explorer. One is a silence of the UI thread that began while
//! Explorer had just started, which is judged once, by the first look of the
//! silence that reads Explorer's age: Explorer growing older meanwhile
//! changes nothing. The other is Hexway's own mark that it starts, takes the
//! taskbar or gives it back, which spares nothing once it is `SPARED_FOR`
//! old. A mark seen during a silence spares the rest of it until then, also
//! once it is taken off: the thread has yet to come back to its messages.
//! Explorer's own taskbar window reading hung excuses nothing: a truly hung
//! Hexway can hang it too.
//! Wait asks again after `ASK_AGAIN_AFTER` of the same hang, and the
//! question closes once every thread responds again. A guardian that never
//! asks only says the hang. Pure, on a clock the caller hands in; the lines
//! it leaves are `hang_lines.rs`'s.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::app::takeover::{WayBack, explorer_starting};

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
/// The silence a thread already has behind it when Windows first reads it
/// hung.
pub(in crate::app) const SILENT_BEFORE_HUNG: Duration = Duration::from_secs(5);
/// The longest silence spared, and the age past which Hexway's mark spares
/// none.
pub(in crate::app) const SPARED_FOR: Duration = Duration::from_secs(60);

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
    /// How long ago Explorer started, `None` when unread or no Explorer
    /// shows a taskbar.
    pub(in crate::app) explorer_age: Option<Duration>,
    /// How long ago Hexway marked that it starts, takes the taskbar or gives
    /// it back, `None` with no mark.
    pub(in crate::app) work_age: Option<Duration>,
}

/// Why a hung Hexway is not asked about yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Spared {
    /// Explorer had just started as the UI thread's silence began.
    ExplorerStarting,
    /// Hexway's mark stood during the silence.
    AtWork,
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
    /// Hexway is hung on `thread`, which is not asked about yet. Once per
    /// hang.
    Spared(HungThread, Spared),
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
    ui: Option<Silence>,
    tray: Option<Silence>,
    /// This hang was said to be spared.
    spared_said: bool,
}

/// A thread's silence, from the first look that read it hung.
#[derive(Clone, Copy, Debug)]
struct Silence {
    since: Duration,
    /// Whether Explorer had just started as it began, once a look of it read
    /// Explorer's age.
    explorer_busy: Option<bool>,
    /// When the newest mark seen during it stops sparing.
    marked_until: Option<Duration>,
}

impl Silence {
    /// The silence after a look at `at` that read a thread `hung`, from the
    /// one `before`; a `gap` starts it again.
    fn after(before: Option<Silence>, hung: Option<bool>, at: Duration, gap: bool, looks: ThreadLooks) -> Option<Silence> {
        if hung != Some(true) {
            return None;
        }
        let began = Silence { since: at, explorer_busy: None, marked_until: None };
        let mut silence = before.filter(|_| !gap).unwrap_or(began);
        if silence.explorer_busy.is_none() {
            let lasted = silence.lasted(at);
            silence.explorer_busy = looks.explorer_age.map(|age| explorer_starting(Some(age.saturating_sub(lasted))));
        }
        if let Some(age) = looks.work_age {
            silence.marked_until = Some(at + SPARED_FOR.saturating_sub(age));
        }
        Some(silence)
    }

    /// How long the thread has been silent at `at`.
    fn lasted(&self, at: Duration) -> Duration {
        at.saturating_sub(self.since) + SILENT_BEFORE_HUNG
    }

    /// Whether it makes Hexway count as hung at `at`.
    fn counts(&self, at: Duration) -> bool {
        at.saturating_sub(self.since) >= HUNG_FOR
    }

    /// Why `thread`, whose silence this is, is spared at `at`, if it is.
    fn spared(&self, thread: HungThread, at: Duration) -> Option<Spared> {
        if self.lasted(at) >= SPARED_FOR {
            None
        } else if thread == HungThread::Ui && self.explorer_busy == Some(true) {
            Some(Spared::ExplorerStarting)
        } else {
            self.marked_until.is_some_and(|until| at < until).then_some(Spared::AtWork)
        }
    }
}

impl HangJudge {
    /// A judge that asks the person when `asks`, else only says the hang.
    pub(in crate::app) fn new(asks: bool) -> HangJudge {
        HangJudge { asks, phase: Phase::Watching, last_look: None, ui: None, tray: None, spared_said: false }
    }

    /// Take the look `looks` made at `at`.
    pub(in crate::app) fn look(&mut self, at: Duration, looks: ThreadLooks) -> HangStep {
        if self.phase == Phase::Ending {
            return HangStep::Nothing;
        }
        let gap = self.last_look.is_some_and(|last| at.saturating_sub(last) > GAP_LIMIT);
        self.last_look = Some(at);
        self.ui = Silence::after(self.ui, looks.ui, at, gap, looks);
        self.tray = Silence::after(self.tray, looks.tray, at, gap, looks);
        let responds = self.ui.is_none() && self.tray.is_none();
        self.spared_said &= !responds;
        let mut hung_threads = [(HungThread::Ui, self.ui), (HungThread::Tray, self.tray)]
            .into_iter()
            .filter_map(|(thread, silence)| Some((thread, silence.filter(|silence| silence.counts(at))?)))
            .map(|(thread, silence)| (thread, silence.spared(thread, at)));
        let hung = hung_threads.clone().find(|(_, spared)| spared.is_none()).map(|(thread, _)| thread);
        let spared = hung_threads.find_map(|(thread, spared)| Some((thread, spared?)));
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
            (Phase::Watching, None) => match spared {
                Some((thread, why)) if !std::mem::replace(&mut self.spared_said, true) => HangStep::Spared(thread, why),
                _ => HangStep::Nothing,
            },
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
