//! Building a window from the settings window's parts: hidden, centred on
//! the screen the request came from, at that screen's scale, the editor
//! window or the settings window, framed in the look's border and given its
//! own icon.

// -- Crate Imports --
use super::AppState;
use super::settings_instance::SettingsInstance;
use super::settings_lifecycle::SettingsOpening;
use super::settings_windows::centred_client;
use crate::config::BarStyle;
use crate::ui::RecordRequest;

impl AppState {
    /// A window built from the settings window's parts, hidden, on the
    /// screen `opening` names: the editor window holding what `record`
    /// names, or the settings window.
    pub(super) fn create_pane(
        &mut self,
        opening: SettingsOpening,
        record: Option<(RecordRequest, bool)>,
    ) -> Option<SettingsInstance> {
        let monitor = self.settings_monitor(opening)?;
        let size = match record {
            Some(_) => crate::ui::RECORD_SIZE,
            None => crate::ui::SETTINGS_SIZE,
        };
        let client = centred_client(&monitor, size);
        let model = self.settings_model();
        let style = self.settings.effective.look.start_style;
        let made = SettingsInstance::new(&self.render_device, (client, monitor.dpi), (model, style), self.catalog(), record);
        let mut instance = match made {
            Ok(instance) => instance,
            Err(error) => {
                eprintln!("hexway: the settings window could not open: {error}");
                return None;
            }
        };
        self.frame_pane(&mut instance);
        Some(instance)
    }

    /// Give a new window its frame's look and its own icon.
    pub(super) fn frame_pane(&self, instance: &mut SettingsInstance) {
        let style = self.settings.effective.look.start_style;
        let border = self.settings.palette.stroke_subtle;
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
        instance.handle.set_frame_look(
            (channel(border.red) << 16) | (channel(border.green) << 8) | channel(border.blue),
            style == BarStyle::Premium,
        );
        instance.follow_own_icon(&self.render_device);
    }
}
