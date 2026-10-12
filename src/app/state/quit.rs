//! Quitting Hexway from Settings > About, after its confirm, or by a close
//! from outside. Bluetooth Hexway turned off, and not kept off, turns back on
//! first, a change waiting to be kept is reverted, a running routine stops
//! (what it opened stays open), a hive switch stops between its steps (what
//! moved stays), the settings window applies what was typed and closes, and
//! the loop ends; dropping the state then flushes the writer and releases
//! every bar. A close from outside only turns Bluetooth back on and ends.

// -- Crate Imports --
use super::AppState;
use crate::platform::request_exit;
use crate::ui::RunChipAction;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy::QUITTING;

/// One thing quitting does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QuitStep {
    RestoreBluetooth,
    RevertGuarded,
    StopRun,
    StopSwitch,
    CloseSettings,
    Exit,
}

/// Quitting from Hexway, in order.
const QUIT: [QuitStep; 6] = [
    QuitStep::RestoreBluetooth,
    QuitStep::RevertGuarded,
    QuitStep::StopRun,
    QuitStep::StopSwitch,
    QuitStep::CloseSettings,
    QuitStep::Exit,
];

/// A close from outside, in order.
const CLOSED_FROM_OUTSIDE: [QuitStep; 2] = [QuitStep::RestoreBluetooth, QuitStep::Exit];

/// What each step of quitting does, asked of whoever quits.
trait Quitting {
    fn turn_bluetooth_back_on(&mut self);
    fn revert_what_waits(&mut self);
    fn stop_the_run(&mut self);
    fn stop_the_switch(&mut self);
    fn close_the_settings(&mut self);
    fn end_the_loop(&mut self);
}

/// Take `steps` in order.
fn quit_by(quitting: &mut impl Quitting, steps: &[QuitStep]) {
    for step in steps {
        match step {
            QuitStep::RestoreBluetooth => quitting.turn_bluetooth_back_on(),
            QuitStep::RevertGuarded => quitting.revert_what_waits(),
            QuitStep::StopRun => quitting.stop_the_run(),
            QuitStep::StopSwitch => quitting.stop_the_switch(),
            QuitStep::CloseSettings => quitting.close_the_settings(),
            QuitStep::Exit => quitting.end_the_loop(),
        }
    }
}

impl AppState {
    /// Quit Hexway.
    pub(super) fn quit_hexway(&mut self) {
        quit_by(self, &QUIT);
    }

    /// A close from outside ends Hexway: Bluetooth Hexway asked off turns
    /// back on first.
    pub(super) fn exit_from_outside(&mut self) {
        quit_by(self, &CLOSED_FROM_OUTSIDE);
    }
}

impl Quitting for AppState {
    fn turn_bluetooth_back_on(&mut self) {
        self.restore_bluetooth_before_quit();
    }

    fn revert_what_waits(&mut self) {
        self.revert_guarded();
    }

    fn stop_the_run(&mut self) {
        if self.runs.runner.is_running() {
            self.answer_run(RunChipAction::Stop);
        }
    }

    fn stop_the_switch(&mut self) {
        self.stop_switch(Phrase::new(QUITTING));
    }

    fn close_the_settings(&mut self) {
        self.close_settings();
    }

    fn end_the_loop(&mut self) {
        request_exit();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CLOSED_FROM_OUTSIDE, QUIT, Quitting, quit_by};

    /// Quitting as a list of what was done.
    #[derive(Default)]
    struct Recorder(Vec<&'static str>);

    impl Quitting for Recorder {
        fn turn_bluetooth_back_on(&mut self) {
            self.0.push("bluetooth");
        }
        fn revert_what_waits(&mut self) {
            self.0.push("revert");
        }
        fn stop_the_run(&mut self) {
            self.0.push("run");
        }
        fn stop_the_switch(&mut self) {
            self.0.push("switch");
        }
        fn close_the_settings(&mut self) {
            self.0.push("settings");
        }
        fn end_the_loop(&mut self) {
            self.0.push("exit");
        }
    }

    #[test]
    fn every_way_out_turns_bluetooth_back_on_first_and_exits_last() {
        let mut quit = Recorder::default();
        quit_by(&mut quit, &QUIT);
        assert_eq!(quit.0, ["bluetooth", "revert", "run", "switch", "settings", "exit"]);
        let mut closed = Recorder::default();
        quit_by(&mut closed, &CLOSED_FROM_OUTSIDE);
        assert_eq!(closed.0, ["bluetooth", "exit"]);
    }
}
