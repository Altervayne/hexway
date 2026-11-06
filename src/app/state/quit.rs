//! Quitting Hexway from Settings > About, after its confirm, for a setup or
//! the uninstaller, or by a close from outside. Bluetooth Hexway turned off,
//! and not kept off, turns back on first, then the Windows taskbar Hexway
//! hides comes back, a change waiting to be kept is reverted, a running
//! routine stops (what it opened stays open), a hive switch stops between its
//! steps (what moved stays), the editor window then the settings window apply
//! what was typed and close, and the loop ends; dropping the state then
//! flushes the writer and releases every bar. A window the Open dialog is up
//! over applies what was typed and stays: the dialog's own loop ends with the
//! quit, and the window goes with the state. Quitting for a setup or the
//! uninstaller asks no confirm and quits as Quit Hexway does, except that a
//! first run stays one: Get started open leaves no fresh `settings.ini`, so it
//! opens again at the next start. A close from outside only turns Bluetooth
//! back on, gives the Windows taskbar back and ends.

// -- Crate Imports --
use super::AppState;
use super::settings_window::Pane;
use super::setup::leave_first_run;
use crate::app::takeover::WayBack;
use crate::platform::request_exit;
use crate::ui::RunChipAction;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy::QUITTING;

/// One thing quitting does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum QuitStep {
    /// Get started, open, is left unfinished: closing Settings then writes
    /// no fresh file.
    LeaveFirstRun,
    RestoreBluetooth,
    /// The Windows taskbar comes back, as quitting or a close from outside.
    RestoreTaskbar(WayBack),
    RevertGuarded,
    StopRun,
    StopSwitch,
    /// The editor window applies what was typed in it and closes.
    CloseEditor,
    CloseSettings,
    Exit,
}

/// Quitting from Hexway, in order.
pub(super) const QUIT: [QuitStep; 8] = [
    QuitStep::RestoreBluetooth,
    QuitStep::RestoreTaskbar(WayBack::Quit),
    QuitStep::RevertGuarded,
    QuitStep::StopRun,
    QuitStep::StopSwitch,
    QuitStep::CloseEditor,
    QuitStep::CloseSettings,
    QuitStep::Exit,
];

/// Quitting for a setup or the uninstaller, in order.
pub(super) const QUIT_FOR_SETUP: [QuitStep; 9] = [
    QuitStep::LeaveFirstRun,
    QuitStep::RestoreBluetooth,
    QuitStep::RestoreTaskbar(WayBack::Quit),
    QuitStep::RevertGuarded,
    QuitStep::StopRun,
    QuitStep::StopSwitch,
    QuitStep::CloseEditor,
    QuitStep::CloseSettings,
    QuitStep::Exit,
];

/// A close from outside, in order.
const CLOSED_FROM_OUTSIDE: [QuitStep; 3] =
    [QuitStep::RestoreBluetooth, QuitStep::RestoreTaskbar(WayBack::ClosedFromOutside), QuitStep::Exit];

/// What each step of quitting does, asked of whoever quits.
pub(super) trait Quitting {
    fn leave_the_first_run(&mut self);
    fn turn_bluetooth_back_on(&mut self);
    fn give_the_taskbar_back(&mut self, way: WayBack);
    fn revert_what_waits(&mut self);
    fn stop_the_run(&mut self);
    fn stop_the_switch(&mut self);
    fn close_the_editor(&mut self);
    fn close_the_settings(&mut self);
    fn end_the_loop(&mut self);
}

/// Take `steps` in order.
pub(super) fn quit_by(quitting: &mut impl Quitting, steps: &[QuitStep]) {
    for step in steps {
        match step {
            QuitStep::LeaveFirstRun => quitting.leave_the_first_run(),
            QuitStep::RestoreBluetooth => quitting.turn_bluetooth_back_on(),
            QuitStep::RestoreTaskbar(way) => quitting.give_the_taskbar_back(*way),
            QuitStep::RevertGuarded => quitting.revert_what_waits(),
            QuitStep::StopRun => quitting.stop_the_run(),
            QuitStep::StopSwitch => quitting.stop_the_switch(),
            QuitStep::CloseEditor => quitting.close_the_editor(),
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

    /// Quit for a setup or the uninstaller, with no confirm.
    pub(super) fn quit_for_setup(&mut self) {
        quit_by(self, &QUIT_FOR_SETUP);
    }

    /// A close from outside ends Hexway: Bluetooth Hexway asked off turns
    /// back on first, then the Windows taskbar comes back. A module's own
    /// program, which took neither, simply ends.
    pub(super) fn exit_from_outside(&mut self) {
        if self.role.is_module() {
            return request_exit();
        }
        quit_by(self, &CLOSED_FROM_OUTSIDE);
    }
}

impl Quitting for AppState {
    fn leave_the_first_run(&mut self) {
        leave_first_run(&mut self.settings_app.get_started);
    }

    fn turn_bluetooth_back_on(&mut self) {
        self.restore_bluetooth_before_quit();
    }

    fn give_the_taskbar_back(&mut self, way: WayBack) {
        self.bring_taskbar_back(way);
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

    fn close_the_editor(&mut self) {
        if self.dialog_owned_by(Pane::Record) {
            self.leave_record_window();
            return;
        }
        self.close_record_window();
    }

    fn close_the_settings(&mut self) {
        if self.dialog_owned_by(Pane::Settings) {
            self.leave_settings_window();
            return;
        }
        self.close_settings();
    }

    fn end_the_loop(&mut self) {
        self.runs.quit_asked = true;
        request_exit();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CLOSED_FROM_OUTSIDE, QUIT, QUIT_FOR_SETUP, Quitting, quit_by};
    use crate::app::takeover::WayBack;

    /// Quitting as a list of what was done.
    #[derive(Default)]
    struct Recorder(Vec<&'static str>);

    impl Quitting for Recorder {
        fn leave_the_first_run(&mut self) {
            self.0.push("first run stays");
        }
        fn turn_bluetooth_back_on(&mut self) {
            self.0.push("bluetooth");
        }
        fn give_the_taskbar_back(&mut self, way: WayBack) {
            self.0.push(match way {
                WayBack::Quit => "taskbar on quit",
                WayBack::ClosedFromOutside => "taskbar on close",
                _ => "taskbar another way",
            });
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
        fn close_the_editor(&mut self) {
            self.0.push("editor");
        }
        fn close_the_settings(&mut self) {
            self.0.push("settings");
        }
        fn end_the_loop(&mut self) {
            self.0.push("exit");
        }
    }

    #[test]
    fn every_way_out_turns_bluetooth_back_on_first_then_gives_the_taskbar_back_and_exits_last() {
        let mut quit = Recorder::default();
        quit_by(&mut quit, &QUIT);
        assert_eq!(quit.0, ["bluetooth", "taskbar on quit", "revert", "run", "switch", "editor", "settings", "exit"]);
        let mut closed = Recorder::default();
        quit_by(&mut closed, &CLOSED_FROM_OUTSIDE);
        assert_eq!(closed.0, ["bluetooth", "taskbar on close", "exit"]);
    }

    #[test]
    fn quitting_for_a_setup_is_quit_hexway_with_the_first_run_left_before_settings_close() {
        let mut setup = Recorder::default();
        quit_by(&mut setup, &QUIT_FOR_SETUP);
        assert_eq!(
            setup.0,
            ["first run stays", "bluetooth", "taskbar on quit", "revert", "run", "switch", "editor", "settings", "exit"]
        );
        assert_eq!(QUIT_FOR_SETUP[1..], QUIT, "every other step is Quit Hexway's");
        let mut quit = Recorder::default();
        quit_by(&mut quit, &QUIT);
        assert!(!quit.0.contains(&"first run stays"), "Quit Hexway still ends Get started");
    }
}
