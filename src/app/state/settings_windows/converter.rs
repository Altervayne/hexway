//! The converter window: one at a time, opened from Start's action or from an
//! answer, on the screen it was asked from, with a button of its own on the
//! bar. An answer asked for while it is open comes forward in its fields.
//! What it remembers for the session (the kind shown, each kind's units, a
//! pixel's density) outlives the window and opens the next one. It asks the
//! app for the clipboard and for Keep on top; Copy's check is timed on the
//! copied flash's timer.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::settings_instance::SettingsInstance;
use super::super::settings_lifecycle::{SettingsOpening, bring_forward};
use super::super::settings_window::Pane;
use super::super::start_close::StartClose;
use super::super::timers::{COPIED_FLASH_STEP, COPIED_FLASH_TIMER};
use super::centred_client;
use crate::ui::{CONVERTER_SIZE, ConverterAction, Prefill};

impl AppState {
    /// Open the converter window on `prefill`, or as it was left without
    /// one; when it is open, bring it forward with `prefill` in its fields.
    pub(in crate::app::state) fn open_converter(&mut self, prefill: Option<Prefill>) {
        let opening = self.asked_from(SettingsOpening::Requested);
        self.close_start(StartClose::HandOver);
        self.drop_hover_card();
        if let Some(instance) = self.settings_app.converter_window.as_mut() {
            if prefill.as_ref().is_some_and(|prefill| instance.view.converter_prefill(prefill)) {
                instance.handle.invalidate_all();
            }
            bring_forward(instance.handle);
            return;
        }
        let Some(monitor) = self.settings_monitor(opening) else {
            return;
        };
        let client = centred_client(&monitor, CONVERTER_SIZE);
        let model = self.settings_model();
        let style = self.settings.effective.look.start_style;
        let opens = (self.settings_app.converter_memory.clone(), prefill.as_ref());
        let made = SettingsInstance::converter(&self.render_device, (client, monitor.dpi), (model, style), self.catalog(), opens);
        let mut instance = match made {
            Ok(instance) => instance,
            Err(error) => {
                eprintln!("hexway: the converter window could not open: {error}");
                return;
            }
        };
        self.frame_pane(&mut instance);
        self.settings_app.converter_window = Some(instance);
        self.settings_app.acting = Pane::Converter;
        self.show_pane(Pane::Converter);
    }

    /// Close the converter window, keeping what it remembers.
    pub(in crate::app::state) fn close_converter(&mut self) {
        let Some(instance) = self.settings_app.converter_window.take() else {
            return;
        };
        if let Some(memory) = instance.view.converter_memory() {
            self.settings_app.converter_memory = memory;
        }
        if self.settings_app.acting == Pane::Converter {
            self.settings_app.acting = Pane::Settings;
        }
        self.refresh_window_lists();
    }

    /// What the converter window asked for.
    pub(in crate::app::state) fn act_on_converter(&mut self, action: ConverterAction) {
        let Some(handle) = self.settings_app.converter_window.as_ref().map(|instance| instance.handle) else {
            return;
        };
        match action {
            ConverterAction::Copy(text) => {
                self.copy_to_clipboard(handle, text);
                let _ = self.host.handle().start_interval_timer(COPIED_FLASH_TIMER, COPIED_FLASH_STEP);
            }
            ConverterAction::KeepOnTop(on) => handle.set_keep_on_top(on),
        }
    }

    /// A step of the copied flash's timer for Copy's check: the window draws
    /// once more when the check's time is up. Whether the check still shows.
    pub(in crate::app::state) fn converter_flash_step(&mut self) -> bool {
        let Some(instance) = self.settings_app.converter_window.as_mut() else {
            return false;
        };
        match instance.view.converter_copied_flash(Instant::now()) {
            Some(true) => true,
            Some(false) => {
                instance.handle.invalidate_all();
                false
            }
            None => false,
        }
    }
}
