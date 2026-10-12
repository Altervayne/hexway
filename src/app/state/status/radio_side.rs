//! The radio tiles and the Bluetooth guard as the status side holds them,
//! apart from any window: what a tile's click asks the network worker for,
//! what a snapshot or a change that could not be sent makes the guard ask
//! for, and what quitting and the session's end send to turn Bluetooth back
//! on. Each takes the clock's time from its caller and sends through what it
//! is handed, so it runs in tests on a made-up clock with no worker.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

// -- Crate Imports --
use super::network_worker::{NetworkCommand, NetworkInput};
use super::status_side::StatusSide;
use crate::app::loop_worker::LoopInput;
use crate::app::status::{GuardStep, refused_since};
use crate::ui::RadioName;

/// The way the session's end reaches the network worker: its sender, while
/// the guard holds.
pub(in crate::app::state) type SessionRestore = Rc<RefCell<Option<Sender<LoopInput<NetworkInput>>>>>;

impl StatusSide {
    /// A click on `name`'s tile at `now`, `guarded` the person's guard
    /// setting: the change to ask the worker for, or `None` when the click
    /// does nothing.
    pub(super) fn press_radio(&mut self, name: RadioName, guarded: bool, now: Duration) -> Option<NetworkCommand> {
        let state = self.shown.network.radio(name)?;
        let on = self.toggles.press(name, state, now)?;
        self.guard.pressed(name, on, guarded, now);
        Some(NetworkCommand::SetRadio(name, on))
    }

    /// `name`'s change could not be sent at `now`: the tile shows the
    /// refusal, and the guard says what it asks for.
    pub(super) fn radio_not_sent(&mut self, name: RadioName, now: Duration) -> GuardStep {
        self.toggles.refused(name, now);
        if name == RadioName::Bluetooth { self.guard.refused(now) } else { GuardStep::None }
    }

    /// The snapshot taken at `now`: the tiles' waits end on what the radios
    /// report, refusals show, and the guard hears Bluetooth's refusals and
    /// its report. Returns what the guard asks for, in order.
    pub(super) fn observe_radios(&mut self, now: Duration) -> Vec<GuardStep> {
        let network = &self.shown.network;
        let refused: Vec<RadioName> = refused_since(self.refusals_seen, network.refusals).collect();
        self.refusals_seen = network.refusals;
        let mut steps = Vec::new();
        for name in refused {
            steps.push(self.radio_not_sent(name, now));
        }
        let network = &self.shown.network;
        if network.radios.is_some() {
            for name in RadioName::ALL {
                self.toggles.reported(name, network.radio(name));
            }
            steps.push(self.guard.reported(network.radio(RadioName::Bluetooth), now));
        }
        steps
    }

    /// Hexway is quitting: when the guard holds, turn Bluetooth back on
    /// through `send`, waiting up to `wait` for Windows' answer. `None` when
    /// nothing was to be put back, else whether it was.
    pub(super) fn restore_before_quit(&mut self, send: impl FnOnce(NetworkCommand) -> bool, wait: Duration) -> Option<bool> {
        if !self.guard.before_quit() {
            return None;
        }
        let (reply, answer) = channel();
        Some(send(NetworkCommand::RestoreBluetooth(reply)) && answer.recv_timeout(wait) == Ok(true))
    }

    /// Give the session's end `worker` while the guard holds, and nothing
    /// otherwise.
    pub(super) fn share_with_session_end(&self, worker: Option<Sender<LoopInput<NetworkInput>>>) {
        *self.session_restore.borrow_mut() = worker.filter(|_| self.guard.holds());
    }
}

/// The radio change a guard's step sends to the network worker, if any.
pub(super) fn guard_command(step: GuardStep) -> Option<NetworkCommand> {
    step.command().map(|(name, on)| NetworkCommand::SetRadio(name, on))
}

/// What the session's end runs: Bluetooth turned back on through what
/// `restore` holds, waiting up to `wait` for Windows' answer. It borrows
/// nothing of the state. Returns whether it put Bluetooth back, for a
/// caller to say when it could not.
pub(super) fn restore_at_session_end(restore: &SessionRestore, wait: Duration) -> Option<bool> {
    let sender = restore.borrow().clone()?;
    let (reply, answer) = channel();
    let asked = sender.send(LoopInput::Work(NetworkInput::Command(NetworkCommand::RestoreBluetooth(reply))));
    Some(asked.is_ok() && answer.recv_timeout(wait) == Ok(true))
}
