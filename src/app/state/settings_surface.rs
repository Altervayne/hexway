//! The settings window's surface following the window: a new size or scale
//! from a resize the person drags, a maximize, a restore or a move across
//! screens, drawn in the same handler so a growing window never shows an
//! empty edge; and the hidden system caret kept at the field being typed in.

// -- Crate Imports --
use super::AppState;
use crate::platform::{PhysicalSize, ScreenRectangle, WindowHandle};
use crate::render::DpiScale;

impl AppState {
    /// Give the settings window its name in the language shown now.
    pub(super) fn retitle_settings_window(&self) {
        if let Some(instance) = &self.settings_app.instance {
            instance
                .handle
                .set_title(self.catalog().text(crate::ui::copy::HEXWAY_SETTINGS));
        }
    }

    /// Whether `window` is the settings window.
    pub(super) fn is_settings_window(&self, window: WindowHandle) -> bool {
        self.settings_app
            .instance
            .as_ref()
            .is_some_and(|instance| instance.handle == window)
    }

    /// The settings window took a new client size or scale.
    pub(super) fn on_settings_resize(&mut self, physical_size: PhysicalSize, dpi: u32) {
        let Some(instance) = self.settings_app.instance.as_mut() else {
            return;
        };
        if let Err(error) = instance.resize(physical_size, dpi) {
            self.note_render_failure("settings resize failed", &error);
            return;
        }
        instance.follow_own_icon(&self.render_device, &self.settings.palette);
        self.draw_settings_now();
    }

    /// The person finished moving or sizing the settings window: its button
    /// goes to the bar of the screen it is on now.
    pub(super) fn on_settings_moved(&mut self) {
        self.sync_settings_window();
        self.refresh_window_lists();
    }

    /// Keep the hidden system caret at the caret of the field being typed in,
    /// so an input method's windows and the Magnifier follow it.
    pub(super) fn place_system_caret(&self) {
        let Some(instance) = &self.settings_app.instance else {
            return;
        };
        let scale = DpiScale::from_dots_per_inch(instance.dpi);
        let caret = instance.view.caret().map(|caret| ScreenRectangle {
            left: scale.logical_to_physical(caret.left),
            top: scale.logical_to_physical(caret.top),
            right: scale.logical_to_physical(caret.right),
            bottom: scale.logical_to_physical(caret.bottom),
        });
        instance.handle.place_system_caret(caret);
    }
}
