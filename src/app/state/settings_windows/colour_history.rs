//! Hexpick's colour history window: one at a time, opened from Start's
//! results or its own button, on the screen it was asked from, with a button
//! of its own on the bar. It lists what the app keeps of Hexpick's two files,
//! the pick history and the favourites, and asks the app for what a click
//! means: copy a format, star a colour, clear the history, pick again. Keep on
//! top is the window's own state, applied to the window at once.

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
use crate::platform::WindowHandle;
use crate::ui::{ColourAction, HISTORY_SIZE, UpdateAct};

impl AppState {
    /// Open the colour history window, or bring it forward when it is open.
    pub(in crate::app::state) fn open_colour_history(&mut self) {
        let opening = self.asked_from(SettingsOpening::Requested);
        self.close_start(StartClose::HandOver);
        self.drop_hover_card();
        self.settings_app.hexpick.read_colours();
        if let Some(instance) = &self.settings_app.colour_window {
            bring_forward(instance.handle);
            return;
        }
        let Some(monitor) = self.settings_monitor(opening) else {
            return;
        };
        let client = centred_client(&monitor, HISTORY_SIZE);
        let model = self.settings_model();
        let style = self.settings.effective.look.start_style;
        let made = SettingsInstance::colour_history(&self.render_device, (client, monitor.dpi), (model, style), self.catalog());
        let mut instance = match made {
            Ok(instance) => instance,
            Err(error) => {
                eprintln!("hexway: the colour history window could not open: {error}");
                return;
            }
        };
        self.frame_pane(&mut instance);
        self.settings_app.colour_window = Some(instance);
        self.settings_app.acting = Pane::ColourHistory;
        self.show_pane(Pane::ColourHistory);
    }

    /// Close the colour history window.
    pub(in crate::app::state) fn close_colour_history(&mut self) {
        if self.settings_app.colour_window.take().is_none() {
            return;
        }
        if self.settings_app.acting == Pane::ColourHistory {
            self.settings_app.acting = Pane::Settings;
        }
        self.refresh_window_lists();
    }

    /// A close asked of the editor window, the colour history window, the
    /// converter window, the modules history window or the window with an
    /// update's notes: the one `window` is
    /// closes, and only it.
    pub(in crate::app::state) fn close_editor_window(&mut self, window: WindowHandle) {
        let is = |instance: Option<&SettingsInstance>| instance.is_some_and(|instance| instance.handle == window);
        if is(self.settings_app.colour_window.as_ref()) {
            self.close_colour_history();
        } else if is(self.settings_app.converter_window.as_ref()) {
            self.close_converter();
        } else if is(self.settings_app.modules_window.as_ref()) {
            self.close_modules_history();
        } else if is(self.settings_app.update_window.as_ref()) {
            self.act_on_update(UpdateAct::CloseDetails);
        } else {
            self.close_record_window();
        }
    }

    /// A format row was copied: its wash fades over the next steps.
    fn start_copied_flash(&mut self) {
        let running = self.settings_app.colour_window.as_mut().is_some_and(|instance| {
            instance.handle.invalidate_all();
            instance.view.history_flash_running(Instant::now())
        });
        if running {
            let _ = self.host.handle().start_interval_timer(COPIED_FLASH_TIMER, COPIED_FLASH_STEP);
        }
    }

    /// A step of the copied row's flash: the window draws its wash again
    /// while it fades, and once more as it ends; the timer stops once it has
    /// faded, the converter's Copy shows no check and no row of the history
    /// window says Copied.
    pub(in crate::app::state) fn on_copied_flash_timer(&mut self) {
        let running = self.settings_app.colour_window.as_mut().is_some_and(|instance| {
            if instance.view.history_flash_held() {
                instance.handle.invalidate_all();
            }
            instance.view.history_flash_running(Instant::now())
        });
        let checked = self.converter_flash_step();
        let copied = self.modules_flash_step();
        if !running && !checked && !copied {
            self.host.handle().stop_timer(COPIED_FLASH_TIMER);
        }
    }

    /// What the colour history window asked for.
    pub(in crate::app::state) fn act_on_colour(&mut self, action: ColourAction) {
        match action {
            ColourAction::Pick => self.toggle_pick(),
            ColourAction::Copy { text, colour } => {
                if let Some(owner) = self.settings_app.colour_window.as_ref().map(|instance| instance.handle) {
                    self.copy_to_clipboard(owner, text.clone());
                }
                self.say_copied_colour(text, colour);
                self.start_copied_flash();
            }
            ColourAction::Star(colour) => self.toggle_favourite(colour),
            ColourAction::ClearHistory => self.clear_pick_history(),
            ColourAction::KeepOnTop(on) => {
                if let Some(instance) = &self.settings_app.colour_window {
                    instance.handle.set_keep_on_top(on);
                }
            }
        }
    }
}
