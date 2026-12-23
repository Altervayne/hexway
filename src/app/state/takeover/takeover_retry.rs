//! The take a start makes, tried again on a one-shot host timer while
//! Explorer may still be starting its taskbar. Each try leaves a trace
//! line; only the last refusal says its lines, the self-check's in
//! `shell-bands.log` and the run chip's, so a start that recovers says
//! nothing. When Explorer had just started before the first try, the log's
//! line says its taskbar was not ready yet rather than that Windows changed
//! a touch. A start that finds another process settling the record waits on
//! the same timer to settle it. A person acting on the takeover, a hold taken another way, or
//! settings that no longer allow it end the tries.

// -- Crate Imports --
use super::super::AppState;
use crate::app::takeover::{
    BandsLog, LOG_FILE_NAME, RetryStep, StartRetry, TakeRefusal, TouchOutcome, taskbar_not_ready_line, touch_detail,
};
use crate::platform::{TimerId, WindowHandle, look_at_explorer, trace_start};
use crate::ui::LineOffer;
use crate::ui::settings_copy as copy;

/// The one-shot wait before a start's next try.
const START_RETRY_TIMER: TimerId = TimerId(71);

/// Why a take changed nothing, as the flow sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TakeRefused {
    /// Hexway holds the taskbar already, or the takeover is barred here.
    Barred,
    /// Another process holds the settle lock.
    Busy,
    /// An earlier hold is not settled.
    Before,
    /// The take itself refused, and gave back what it changed.
    Take(TakeRefusal),
}

impl AppState {
    /// The start's take, on a trial as `trial` says: its first try.
    pub(super) fn take_at_start(&mut self, trial: Option<bool>) {
        let explorer_age = look_at_explorer().and_then(|look| look.age);
        self.takeover.start_retry = StartRetry::begin(trial, explorer_age);
        self.try_start_take();
    }

    /// One try of the start's take: a refusal an Explorer still starting
    /// causes is tried again after the next wait, any other or the last is
    /// said.
    fn try_start_take(&mut self) {
        let tried = self.takeover.start_retry.try_made();
        trace_start("take try", || format!("(try={tried} by=start)"));
        let refused = match self.take_taskbar(self.takeover.start_retry.trial()) {
            Ok(()) => return,
            Err(refused) => refused,
        };
        let retry = &mut self.takeover.start_retry;
        let next = match refused {
            TakeRefused::Take(refusal) => retry.refused(Some(refusal)),
            TakeRefused::Busy => retry.lock_held(),
            TakeRefused::Barred | TakeRefused::Before => retry.refused(None),
        };
        if self.wait_for_next_try(next) {
            return;
        }
        eprintln!("hexway: the Windows taskbar could not be hidden at start, so Hexway runs beside it");
        let not_ready = self.takeover.start_retry.explorer_was_starting().then_some(tried);
        self.say_take_refused(refused, not_ready);
    }

    /// Start the wait `next` asks for before the start's next try. Returns
    /// whether one comes.
    fn wait_for_next_try(&mut self, next: RetryStep) -> bool {
        let RetryStep::Again(wait) = next else {
            return false;
        };
        match self.host.handle().start_interval_timer(START_RETRY_TIMER, wait) {
            Ok(()) => trace_start("take retry", || format!("(after_ms={})", wait.as_millis())),
            Err(error) => {
                eprintln!("hexway: the next try at hiding the Windows taskbar could not be scheduled: {error}");
                self.takeover.start_retry.stop();
                return false;
            }
        }
        true
    }

    /// The start found another process settling the record: it settles after
    /// the next wait, or, after the last, leaves the taskbar as it is and
    /// says so when it was to be hidden.
    pub(super) fn wait_to_settle(&mut self) {
        let next = self.takeover.start_retry.lock_held();
        if self.wait_for_next_try(next) {
            return;
        }
        eprintln!("hexway: the Windows taskbar is being settled by another process, so this start leaves it as it is");
        let kept = self.screens.state.shell.kept_here(self.takeover.installation.as_deref());
        if kept && !self.settings.config_file.shell_lock.any() {
            self.say_take_refused(TakeRefused::Busy, None);
        }
    }

    /// The wait before the start's next try, when `timer` on `window` is
    /// it. Returns whether it was.
    pub(in crate::app::state) fn on_start_retry_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        if window != self.host.handle() || timer != START_RETRY_TIMER {
            return false;
        }
        window.stop_timer(START_RETRY_TIMER);
        let holds = self.takeover.phase.holds();
        if self.takeover.start_retry.waits_to_settle() {
            if self.takeover.start_retry.due(holds, true) {
                self.settle_at_start(true);
            }
            return true;
        }
        let side = &self.takeover;
        let kept = self.screens.state.shell.kept_here(side.installation.as_deref());
        let allowed = kept && !side.unclean && !self.settings.config_file.shell_lock.any() && !self.takeover_barred();
        if self.takeover.start_retry.due(holds, allowed) {
            self.try_start_take();
        }
        true
    }

    /// End the start's tries: the person acts on the takeover, or a hold
    /// is given back.
    pub(super) fn stop_start_retry(&mut self) {
        self.takeover.start_retry.stop();
        self.host.handle().stop_timer(START_RETRY_TIMER);
    }

    /// Say a take refused as `refused`: a refusal by a self-check in
    /// `shell-bands.log`, as Explorer's taskbar not ready yet after
    /// `not_ready` tries when it had just started, and the run chip's line.
    pub(super) fn say_take_refused(&mut self, refused: TakeRefused, not_ready: Option<usize>) {
        let touch = match refused {
            TakeRefused::Barred => return,
            TakeRefused::Busy | TakeRefused::Before => None,
            TakeRefused::Take(refusal) => refusal.touch(),
        };
        match (touch, not_ready) {
            (Some(touch), Some(tries)) => {
                let build = self.takeover.build;
                trace_start("taskbar not ready", || touch_detail(touch, build));
                let path = self.takeover.record.as_ref().map(|record| record.path().with_file_name(LOG_FILE_NAME));
                BandsLog::default().write(path.as_deref(), &[taskbar_not_ready_line(touch, build, tries)]);
            }
            (Some(touch), None) => self.say_touch_failed(touch, TouchOutcome::NotHidden),
            (None, _) => {}
        }
        self.say_taskbar_line(copy::TASKBAR_NOT_HIDDEN, Some(LineOffer::RetryTaskbar));
    }
}
