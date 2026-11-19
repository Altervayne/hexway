//! Quitting for a setup or the uninstaller, past the step list: with Get
//! started open, the same first-run calls Hexway's own quit makes leave no
//! fresh `settings.ini`, where Quit Hexway writes it; and the host's request
//! reaches that quit. Every quit closes the editor window, then Settings,
//! then ends.

// -- Crate Imports --
use super::super::quit::{QUIT, QUIT_FOR_SETUP, QuitStep, Quitting, quit_by};
use super::first_run::{end_first_run, leave_first_run};
use crate::app::takeover::WayBack;
use crate::config::{SettingsSession, SettingsStore, StoreSource};

/// A first run with Get started open: no `settings.ini` on disk.
struct FirstRun {
    get_started: bool,
    session: SettingsSession,
    /// Whether closing Settings handed a fresh file to the writer.
    fresh_file: bool,
}

impl FirstRun {
    fn open() -> FirstRun {
        let absent = SettingsStore::empty(StoreSource::Absent);
        FirstRun { get_started: true, session: SettingsSession::new(absent, None, true), fresh_file: false }
    }
}

impl Quitting for FirstRun {
    fn stop_the_recording(&mut self) {}
    fn leave_the_first_run(&mut self) {
        leave_first_run(&mut self.get_started);
    }
    fn turn_bluetooth_back_on(&mut self) {}
    fn give_the_taskbar_back(&mut self, _way: WayBack) {}
    fn revert_what_waits(&mut self) {}
    fn stop_the_run(&mut self) {}
    fn stop_the_switch(&mut self) {}
    fn close_the_snap_editors(&mut self) {}
    fn close_the_editor(&mut self) {}
    fn close_the_settings(&mut self) {
        // What closing Settings does with Get started, as `finish_get_started`.
        if let Some(committed) = end_first_run(&mut self.get_started, &mut self.session) {
            self.fresh_file |= committed.snapshot.is_some();
        }
    }
    fn end_the_loop(&mut self) {}
}

#[test]
fn quitting_for_a_setup_with_get_started_open_writes_no_settings_file() {
    let mut setup = FirstRun::open();
    quit_by(&mut setup, &QUIT_FOR_SETUP);
    assert!(!setup.fresh_file, "the first run stays one");
    assert!(!setup.get_started);
    let mut quit = FirstRun::open();
    quit_by(&mut quit, &QUIT);
    assert!(quit.fresh_file, "Quit Hexway still ends Get started with the fresh file");
    assert!(QUIT_FOR_SETUP.iter().position(|step| *step == QuitStep::LeaveFirstRun)
        < QUIT_FOR_SETUP.iter().position(|step| *step == QuitStep::CloseSettings));
}

#[test]
fn the_host_s_quit_request_reaches_quit_for_setup() {
    let procedure = include_str!("../../../platform/system_messages.rs");
    assert!(procedure.contains("message if is_quit_for_setup(message) => {"));
    assert!(procedure.contains("receive_system_broadcast(window, SystemEvent::QuitForSetup,"));
    let routing = include_str!("../tick_work.rs");
    assert!(routing.contains("SystemEvent::QuitForSetup => self.quit_for_setup(),"));
    let quit = include_str!("../quit.rs");
    assert!(quit.contains("quit_by(self, &QUIT_FOR_SETUP);"));
    // Hexway's own quit makes the same first-run calls the test above makes.
    assert!(quit.contains("leave_first_run(&mut self.settings_app.get_started);"));
    let first_run = include_str!("first_run.rs");
    assert!(first_run.contains("end_first_run(&mut self.settings_app.get_started, &mut self.settings.session)"));
    let closing = include_str!("../settings_lifecycle.rs");
    assert!(closing.contains("self.finish_get_started();"));
}

#[test]
fn every_quit_closes_the_editor_window_then_settings_then_ends() {
    for steps in [&QUIT[..], &QUIT_FOR_SETUP[..]] {
        let last = &steps[steps.len() - 3..];
        assert_eq!(last, [QuitStep::CloseEditor, QuitStep::CloseSettings, QuitStep::Exit], "{steps:?}");
        assert_eq!(steps.iter().filter(|step| **step == QuitStep::CloseEditor).count(), 1, "{steps:?}");
    }
}
