//! The window with a version's notes: one at a time, opened from the update's
//! card, the line after an update or About, on the screen it was asked from,
//! with a button of its own on the bar. What it holds and whether it is open
//! are the update's state to say: its cross only says that the person closed
//! it.

// -- Crate Imports --
use super::super::AppState;
use super::super::settings_instance::SettingsInstance;
use super::super::settings_lifecycle::{SettingsOpening, bring_forward};
use super::super::settings_window::Pane;
use super::centred_client;
use crate::render::DpiScale;
use crate::ui::{DetailsFace, UpdateAct, details_size};

impl AppState {
    /// Show `face` in the window, opened when it is not.
    pub(in crate::app::state) fn show_update_details(&mut self, face: DetailsFace) {
        if let Some(instance) = self.settings_app.update_window.as_mut() {
            if instance.view.set_update_face(face) {
                instance.handle.invalidate_all();
            }
            return;
        }
        let Some(monitor) = self.settings_monitor(SettingsOpening::Requested) else {
            return;
        };
        let room = DpiScale::from_dots_per_inch(monitor.dpi).physical_to_logical(monitor.work_area.height());
        let client = centred_client(&monitor, details_size(&face, room));
        let look = (self.settings_model(), self.settings.effective.look.start_style);
        match SettingsInstance::update_details(&self.render_device, (client, monitor.dpi), look, self.catalog(), face) {
            Ok(mut instance) => {
                self.frame_pane(&mut instance);
                self.settings_app.update_window = Some(instance);
                self.settings_app.acting = Pane::Update;
                self.show_pane(Pane::Update);
            }
            Err(error) => {
                eprintln!("hexway: the window with the update's notes could not open: {error}");
                self.act_on_update(UpdateAct::CloseDetails);
            }
        }
    }

    /// The person asked for the notes: their window comes to the front when it
    /// was already open.
    pub(in crate::app::state) fn raise_update_details(&self) {
        if let Some(instance) = &self.settings_app.update_window {
            bring_forward(instance.handle);
        }
    }

    /// The state holds no notes any more: the window goes.
    pub(in crate::app::state) fn drop_update_details(&mut self) {
        if self.settings_app.update_window.take().is_none() {
            return;
        }
        if self.settings_app.acting == Pane::Update {
            self.settings_app.acting = Pane::Settings;
        }
        self.refresh_window_lists();
    }
}
