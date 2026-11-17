//! The radio tiles and the Bluetooth guard on the UI thread. A click asks the
//! network worker for the other state and the tile waits for Windows to
//! report it; turning Bluetooth off from here starts the guard, whose
//! countdown shows on the run chip with "Keep off" and survives the panel
//! closing. Every decision is the status side's and the guard's; this side
//! carries out the step it returns: the countdown's line, the revert sent to
//! the worker, the line saying the revert failed, with Retry. A revert that
//! cannot even be sent counts as refused. Quitting turns Bluetooth back on
//! first, waiting a bounded moment for Windows' answer, and so does the
//! session ending, through what the guard shares with it. The status side's
//! clock runs the waits and the countdown, checked at every tick of the
//! clock and when the machine wakes.

// -- Std Imports --
use std::rc::Rc;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::network_worker::{NetworkInput, NetworkWorker};
use super::radio_side::{guard_command, restore_at_session_end};
use crate::app::quiet::LineKind;
use crate::app::session_end::SessionEndWork;
use crate::app::status::GuardStep;
use crate::platform::set_session_end_action;
use crate::ui::copy::{GUARD_FAILED, GUARD_LINE, KEPT_OFF, Phrase};
use crate::ui::{LineOffer, RadioName};

/// How long the line saying Bluetooth stays off shows.
const KEPT_OFF_SHOWN: Duration = Duration::from_secs(3);
/// How long the line saying the revert failed shows before the clock shows
/// it again, until Bluetooth is on or the line is dismissed.
const FAILED_SHOWN: Duration = Duration::from_secs(60);
/// How long quitting waits for Windows to turn Bluetooth back on.
pub(in crate::app) const QUIT_WAIT: Duration = Duration::from_secs(3);
/// How long the session's end waits for it, with the settings' flush well
/// inside the time Windows gives.
const SESSION_END_WAIT: Duration = Duration::from_secs(2);

impl AppState {
    /// A click on `name`'s tile: ask for its other state, unless it waits for
    /// Windows already or is unavailable.
    pub(super) fn toggle_radio(&mut self, name: RadioName) {
        let now = self.status.clock();
        let guarded = self.settings.effective.quick_settings.bluetooth_guard;
        let Some(command) = self.status.press_radio(name, guarded, now) else {
            return;
        };
        if !self.send_network(command) {
            let step = self.status.radio_not_sent(name, now);
            self.take_guard_step(step);
        }
        self.share_guard_with_session_end();
        self.refresh_status_feed();
    }

    /// The person kept Bluetooth off, from the panel or the chip.
    pub(in crate::app::state) fn keep_bluetooth_off(&mut self) {
        if !self.status.guard.keep_off() {
            return;
        }
        self.runs.runner.withdraw_line(LineOffer::KeepOff);
        self.runs.runner.note_line(Phrase::new(KEPT_OFF), None, KEPT_OFF_SHOWN, Instant::now());
        self.after_runner_input(Vec::new());
        self.share_guard_with_session_end();
        self.refresh_status_feed();
    }

    /// The person asked, from the chip, to try turning Bluetooth on again.
    pub(in crate::app::state) fn retry_bluetooth(&mut self) {
        let step = self.status.guard.try_again(self.status.clock());
        self.take_guard_step(step);
    }

    /// The person closed the line saying the revert failed.
    pub(in crate::app::state) fn dismiss_bluetooth_failure(&mut self) {
        self.status.guard.dismiss();
        self.share_guard_with_session_end();
        self.follow_status_modules();
    }

    /// A new snapshot came: the steps the guard asks for are carried out.
    pub(super) fn observe_radios(&mut self) {
        let steps = self.status.observe_radios(self.status.clock());
        for step in steps {
            self.take_guard_step(step);
        }
    }

    /// A second passed, or the machine woke: the guard moves on with the
    /// clock, and the tiles show what their waits became.
    pub(in crate::app::state) fn tick_radios(&mut self) {
        let now = self.status.clock();
        let step = self.status.guard.tick(now);
        self.take_guard_step(step);
        let second_ago = now.saturating_sub(Duration::from_secs(1));
        if self.status.toggles.deadline(second_ago).is_some_and(|deadline| deadline <= now) {
            self.refresh_status_feed();
        }
    }

    /// Hexway is quitting: Bluetooth Hexway asked off turns back on first,
    /// waiting a bounded moment for Windows' answer.
    pub(in crate::app::state) fn restore_bluetooth_before_quit(&mut self) {
        let worker = self.workers.network.as_ref();
        let send = |command| worker.is_some_and(|worker| worker.send(NetworkInput::Command(command)));
        if self.status.restore_before_quit(send, QUIT_WAIT) == Some(false) {
            eprintln!("hexway: Bluetooth could not be turned back on before quitting");
        }
        self.share_guard_with_session_end();
    }

    /// Have the session's end turn Bluetooth back on while the guard holds.
    pub(in crate::app::state) fn restore_bluetooth_at_session_end(&self) {
        let restore = Rc::clone(&self.status.session_restore);
        set_session_end_action(SessionEndWork::RestoreBluetooth.rank(), move || {
            if restore_at_session_end(&restore, SESSION_END_WAIT) == Some(false) {
                eprintln!("hexway: Bluetooth could not be turned back on before the session ended");
            }
        });
    }

    /// Carry out what the guard asked for: its line, and the revert it
    /// sends, which counts as refused when it cannot be sent.
    fn take_guard_step(&mut self, step: GuardStep) {
        match step {
            GuardStep::None => {}
            GuardStep::Countdown(seconds) => self.show_guard_line(seconds),
            GuardStep::TurnOn | GuardStep::End => self.end_guard_line(),
            GuardStep::Failed => {
                eprintln!("hexway: Bluetooth could not be turned back on");
                self.show_failed_line();
            }
            GuardStep::StillFailed => self.show_failed_line(),
        }
        let sent = guard_command(step).is_none_or(|command| self.send_network(command));
        if !sent {
            let failed = self.status.guard.refused(self.status.clock());
            self.take_guard_step(failed);
        }
        self.share_guard_with_session_end();
    }

    /// Give the session's end the network worker while the guard holds.
    fn share_guard_with_session_end(&self) {
        self.status.share_with_session_end(self.workers.network.as_ref().map(NetworkWorker::sender));
    }

    /// The countdown's line on the run chip with `seconds` left, unless
    /// another line shows: the countdown's comes back once that one goes.
    fn show_guard_line(&mut self, seconds: u32) {
        if self.runs.runner.line_offer().is_some_and(|offer| offer != Some(LineOffer::KeepOff)) {
            return;
        }
        let line = Phrase::new(GUARD_LINE).with("seconds", seconds.to_string());
        let shown_for = Duration::from_secs(u64::from(seconds));
        // A safety line: never held by Quiet mode or Focus.
        let calm = self.status.quiet.calm;
        let Some(line) = self.status.quiet.held.offer(LineKind::Safety, line, calm) else {
            return;
        };
        self.runs.runner.note_line(line, Some(LineOffer::KeepOff), shown_for, Instant::now());
        self.after_runner_input(Vec::new());
    }

    /// The line saying the revert failed, with Retry, unless a line shows
    /// already: it comes back once that one goes.
    fn show_failed_line(&mut self) {
        if self.runs.runner.line_offer().is_some() {
            return;
        }
        let line = Phrase::new(GUARD_FAILED);
        self.runs.runner.note_failed_line(line, Some(LineOffer::RetryBluetooth), FAILED_SHOWN, Instant::now());
        self.after_runner_input(Vec::new());
        self.refresh_status_feed();
    }

    /// The countdown, or the failure, ended: its line leaves the chip.
    fn end_guard_line(&mut self) {
        self.runs.runner.withdraw_line(LineOffer::KeepOff);
        self.runs.runner.withdraw_line(LineOffer::RetryBluetooth);
        self.after_runner_input(Vec::new());
        self.refresh_status_feed();
    }
}
