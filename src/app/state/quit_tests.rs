//! The order quitting takes its steps in, each way out: a recording is asked
//! to stop first, Bluetooth comes back before the taskbar, and the loop
//! ends last.

// -- Crate Imports --
use super::quit::{CLOSED_FROM_OUTSIDE, QUIT, QUIT_FOR_SETUP, Quitting, quit_by};
use crate::app::takeover::WayBack;

/// Quitting as a list of what was done.
#[derive(Default)]
struct Steps(Vec<&'static str>);

impl Quitting for Steps {
    fn stop_the_recording(&mut self) {
        self.0.push("recording");
    }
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
    fn close_the_snap_editors(&mut self) {
        self.0.push("snap editors");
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
fn every_way_out_stops_a_recording_first_then_turns_bluetooth_back_on_gives_the_taskbar_back_and_exits_last() {
    let mut quit = Steps::default();
    quit_by(&mut quit, &QUIT);
    assert_eq!(
        quit.0,
        ["recording", "bluetooth", "taskbar on quit", "revert", "run", "switch", "snap editors", "editor", "settings", "exit"]
    );
    let mut closed = Steps::default();
    quit_by(&mut closed, &CLOSED_FROM_OUTSIDE);
    assert_eq!(closed.0, ["recording", "bluetooth", "taskbar on close", "exit"]);
}

#[test]
fn quitting_for_a_setup_is_quit_hexway_with_the_first_run_left_before_settings_close() {
    let mut setup = Steps::default();
    quit_by(&mut setup, &QUIT_FOR_SETUP);
    assert_eq!(
        setup.0,
        [
            "recording", "first run stays", "bluetooth", "taskbar on quit", "revert", "run", "switch", "snap editors", "editor",
            "settings", "exit",
        ]
    );
    assert_eq!(setup.0[0], "recording", "the file finishes within the time a setup waits");
    let mut quit = Steps::default();
    quit_by(&mut quit, &QUIT);
    assert!(!quit.0.contains(&"first run stays"), "Quit Hexway still ends Get started");
    let mut without_first_run = QUIT_FOR_SETUP.to_vec();
    without_first_run.remove(1);
    assert_eq!(without_first_run, QUIT, "every other step is Quit Hexway's");
}
