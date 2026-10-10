//! The first run: no `settings.ini` on disk. Hexway starts as usual and
//! opens its settings on Get started, writing nothing. The person's first
//! change writes the file as any change does; Done, or closing the window,
//! ends the first run and writes the fresh file when there still is none.
//! Start with Windows lives in the registry, read fresh and written only by
//! its switch.

// -- Crate Imports --
use super::super::AppState;
use super::super::settings_lifecycle::SettingsOpening;
use crate::config::{StoreSource, empty_start_page};
use crate::platform::{SIGN_IN_RUN, hexway_command, read_run_value, write_run_value};
use crate::ui::Page;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

impl AppState {
    /// Once started: with no `settings.ini` on disk, open Get started.
    pub(in crate::app::state) fn offer_get_started(&mut self) {
        if self.settings.session.store().source() != StoreSource::Absent {
            return;
        }
        self.show_get_started();
    }

    /// Show Get started: on the first run, or asked for again from About.
    pub(in crate::app::state) fn show_get_started(&mut self) {
        self.settings_app.get_started = true;
        self.open_settings(SettingsOpening::Requested);
        self.refresh_settings_window();
        self.with_view(|view| view.go_to(Page::GetStarted));
    }

    /// End Get started: the fresh file is written when there is none, and
    /// the page leaves the rail.
    pub(in crate::app::state) fn finish_get_started(&mut self) {
        if !std::mem::take(&mut self.settings_app.get_started) {
            return;
        }
        let committed = self.settings.session.create_fresh_file();
        self.hand_to_writer(committed);
        self.refresh_settings_window();
        self.with_view(|view| view.go_to(Page::Appearance));
    }

    /// "Start empty instead": Start gets one empty page, as one step.
    pub(in crate::app::state) fn start_empty(&mut self) {
        let held = self.held_ids();
        let store = self.settings.session.store();
        let Some(operation) = empty_start_page(store, &mut self.record_ids, &held) else {
            return;
        };
        let label = Phrase::new(copy::STEP_START_EMPTY);
        self.commit_settings_change(label, vec![operation], None, None);
        self.refresh_start_layout(Default::default());
    }

    /// Whether Hexway starts with Windows; `None` when the registry says
    /// nothing readable.
    pub(in crate::app::state) fn starts_with_windows(&self) -> Option<bool> {
        read_run_value(SIGN_IN_RUN)
            .ok()
            .map(|value| value.is_some())
    }

    /// Turn Start with Windows on or off.
    pub(in crate::app::state) fn set_start_with_windows(&mut self, on: bool) {
        let command = if on { hexway_command() } else { None };
        if on && command.is_none() {
            eprintln!("hexway: Hexway's own path is unknown, so it cannot start with Windows");
            return;
        }
        if let Err(error) = write_run_value(SIGN_IN_RUN, command.as_deref()) {
            eprintln!("hexway: Start with Windows was not changed: {error}");
        }
        self.refresh_settings_window();
    }
}
