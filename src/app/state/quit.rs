//! Quitting Hexway from Settings > About, after its confirm, for a setup or
//! the uninstaller, or by a close from outside. A recording is asked to stop
//! first, so its file finishes while the rest runs and within the time a
//! setup waits. Bluetooth Hexway turned off, and not kept off, turns back on
//! next, then the Windows taskbar Hexway hides comes back, a change waiting
//! to be kept is reverted, a running routine stops (what it opened stays
//! open), a hive switch stops between its steps (what moved stays), every
//! Hexsnap editor closes, the editor window then the settings window apply
//! what was typed and close. Before any of it, an editor's output under way
//! ends and each editor holding edits asks in turn; Cancel stops the quit.
//! A quit for a setup begins only once no editor holds work not saved: that
//! editor asks, and Hexway runs on (`setup_hold`). The loop ends
//! once the recording finished its file and the editors' saves and copies
//! landed (`exit_after_recordings`); dropping the state then flushes the writer
//! and releases every bar. A window the Open dialog is up over applies what
//! was typed and stays: the dialog's own loop ends with the quit, and the
//! window goes with the state. Quitting for a setup or the uninstaller asks
//! no confirm and quits as Quit Hexway does, except that a first run stays
//! one: Get started open leaves no fresh `settings.ini`, so it opens again
//! at the next start. A close from outside only stops a recording, turns
//! Bluetooth back on, gives the Windows taskbar back and ends.

// -- Crate Imports --
use super::AppState;
use super::settings_window::Pane;
use super::setup::leave_first_run;
use crate::app::takeover::WayBack;
use crate::platform::explorer_answers_quit;
use crate::ui::RunChipAction;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy::QUITTING;

/// One thing quitting does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum QuitStep {
    /// A recording is asked to stop and finish its file.
    StopRecording,
    /// Get started, open, is left unfinished: closing Settings then writes
    /// no fresh file.
    LeaveFirstRun,
    RestoreBluetooth,
    /// The Windows taskbar comes back, as quitting or a close from outside.
    RestoreTaskbar(WayBack),
    RevertGuarded,
    StopRun,
    StopSwitch,
    /// Every Hexsnap editor closes, so none stays to take clicks while the
    /// workers stop.
    CloseSnapEditors,
    /// The editor window applies what was typed in it and closes.
    CloseEditor,
    CloseSettings,
    Exit,
}

/// Quitting from Hexway, in order.
pub(super) const QUIT: [QuitStep; 10] = [
    QuitStep::StopRecording,
    QuitStep::RestoreBluetooth,
    QuitStep::RestoreTaskbar(WayBack::Quit),
    QuitStep::RevertGuarded,
    QuitStep::StopRun,
    QuitStep::StopSwitch,
    QuitStep::CloseSnapEditors,
    QuitStep::CloseEditor,
    QuitStep::CloseSettings,
    QuitStep::Exit,
];

/// Quitting for a setup or the uninstaller, in order.
pub(super) const QUIT_FOR_SETUP: [QuitStep; 11] = [
    QuitStep::StopRecording,
    QuitStep::LeaveFirstRun,
    QuitStep::RestoreBluetooth,
    QuitStep::RestoreTaskbar(WayBack::Quit),
    QuitStep::RevertGuarded,
    QuitStep::StopRun,
    QuitStep::StopSwitch,
    QuitStep::CloseSnapEditors,
    QuitStep::CloseEditor,
    QuitStep::CloseSettings,
    QuitStep::Exit,
];

/// A close from outside, in order.
pub(super) const CLOSED_FROM_OUTSIDE: [QuitStep; 4] = [
    QuitStep::StopRecording,
    QuitStep::RestoreBluetooth,
    QuitStep::RestoreTaskbar(WayBack::ClosedFromOutside),
    QuitStep::Exit,
];

/// What each step of quitting does, asked of whoever quits.
pub(super) trait Quitting {
    fn stop_the_recording(&mut self);
    fn leave_the_first_run(&mut self);
    fn turn_bluetooth_back_on(&mut self);
    fn give_the_taskbar_back(&mut self, way: WayBack);
    fn revert_what_waits(&mut self);
    fn stop_the_run(&mut self);
    fn stop_the_switch(&mut self);
    fn close_the_snap_editors(&mut self);
    fn close_the_editor(&mut self);
    fn close_the_settings(&mut self);
    fn end_the_loop(&mut self);
}

/// Take `steps` in order.
pub(super) fn quit_by(quitting: &mut impl Quitting, steps: &[QuitStep]) {
    for step in steps {
        match step {
            QuitStep::StopRecording => quitting.stop_the_recording(),
            QuitStep::LeaveFirstRun => quitting.leave_the_first_run(),
            QuitStep::RestoreBluetooth => quitting.turn_bluetooth_back_on(),
            QuitStep::RestoreTaskbar(way) => quitting.give_the_taskbar_back(*way),
            QuitStep::RevertGuarded => quitting.revert_what_waits(),
            QuitStep::StopRun => quitting.stop_the_run(),
            QuitStep::StopSwitch => quitting.stop_the_switch(),
            QuitStep::CloseSnapEditors => quitting.close_the_snap_editors(),
            QuitStep::CloseEditor => quitting.close_the_editor(),
            QuitStep::CloseSettings => quitting.close_the_settings(),
            QuitStep::Exit => quitting.end_the_loop(),
        }
    }
}

impl AppState {
    /// Quit Hexway, once no editor's output is under way and each edited
    /// editor has answered in turn; Cancel on any one stops the quit.
    pub(super) fn quit_hexway(&mut self) {
        if self.editors_hold_quit() {
            return;
        }
        quit_by(self, &QUIT);
    }

    /// Quit for a setup or the uninstaller, with no confirm, unless an editor
    /// holds work not saved: Setup then waits and asks again.
    pub(super) fn quit_for_setup(&mut self) {
        if self.editors_hold_setup() {
            return;
        }
        self.note_setup_ask();
        quit_by(self, &QUIT_FOR_SETUP);
    }

    /// Setup or the uninstaller asked a module's own program to quit: it
    /// ends once a recording's file and a still's save are done, its stops
    /// within their limit, unless an editor holds work not saved.
    pub(super) fn quit_module_for_setup(&mut self) {
        if self.editors_hold_setup() {
            return;
        }
        self.close_snap_editors();
        self.note_setup_ask();
        self.exit_after_recordings();
    }

    /// A close from outside ends Hexway: a recording is asked to stop, then
    /// Bluetooth Hexway asked off turns back on, then the Windows taskbar
    /// comes back. A module's own program, which took neither, ends once a
    /// recording's file is finished.
    pub(super) fn exit_from_outside(&mut self) {
        if self.role.is_module() {
            return self.exit_after_recordings();
        }
        quit_by(self, &CLOSED_FROM_OUTSIDE);
    }
}

impl Quitting for AppState {
    fn stop_the_recording(&mut self) {
        self.stop_recordings_for_exit();
    }

    fn leave_the_first_run(&mut self) {
        leave_first_run(&mut self.settings_app.get_started);
    }

    fn turn_bluetooth_back_on(&mut self) {
        self.restore_bluetooth_before_quit();
    }

    fn give_the_taskbar_back(&mut self, way: WayBack) {
        // An Explorer that does not answer is asked nothing more from here on.
        explorer_answers_quit();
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

    fn close_the_snap_editors(&mut self) {
        self.close_snap_editors();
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
        self.stop_shelf_drag();
        self.runs.quit_asked = true;
        self.exit_after_recordings();
    }
}
