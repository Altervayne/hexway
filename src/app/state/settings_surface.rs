//! The settings window's and the editor window's surfaces following their
//! windows: a new size or scale from a resize the person drags, a maximize,
//! a restore or a move across screens, drawn in the same handler so a
//! growing window never shows an empty edge; and the hidden system caret
//! kept at the field being typed in.

// -- Crate Imports --
use super::AppState;
use super::settings_window::Pane;
use crate::platform::{PhysicalSize, ScreenRectangle, TimerId, WindowHandle};
use crate::render::DpiScale;

/// The next frame of a row's picture that plays, on its settings window.
pub(super) const PICTURE_TIMER: TimerId = TimerId(84);

impl AppState {
    /// Give the settings window and the editor window their names in the
    /// language shown now.
    pub(super) fn retitle_settings_window(&mut self) {
        if let Some(instance) = &self.settings_app.instance {
            instance
                .handle
                .set_title(self.catalog().text(crate::ui::copy::HEXWAY_SETTINGS));
        }
        self.retitle_record_window();
        if let Some(instance) = &self.settings_app.colour_window {
            instance.handle.set_title(self.catalog().text(crate::ui::settings_copy::HISTORY_TITLE));
        }
        if let Some(instance) = &self.settings_app.converter_window {
            instance.handle.set_title(self.catalog().text(crate::ui::CONVERTER_TITLE));
        }
        if let Some(instance) = &self.settings_app.modules_window {
            instance.handle.set_title(self.catalog().text(crate::ui::copy::MODULES_HISTORY_TITLE));
        }
        if let Some(instance) = &self.settings_app.update_window {
            instance.handle.set_title(self.catalog().text(crate::ui::UPDATE_DETAILS_TITLE));
        }
    }

    /// Whether `window` is the settings window, the editor window or the
    /// colour history window.
    pub(super) fn is_settings_window(&self, window: WindowHandle) -> bool {
        self.settings_app.pane_of(window).is_some()
    }

    /// The next frame of a picture that plays is due, when `timer` on `window`
    /// is it. Returns whether it was.
    pub(super) fn on_picture_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        if timer != PICTURE_TIMER || !self.is_settings_window(window) {
            return false;
        }
        window.stop_timer(PICTURE_TIMER);
        if let Some(pane) = self.settings_app.pane_of(window)
            && let Some(instance) = self.settings_app.pane_mut(pane)
        {
            instance.view.ring_hold_due(std::time::Instant::now());
        }
        window.invalidate_all();
        true
    }

    /// `pane`'s window took a new client size or scale.
    pub(super) fn on_settings_resize(&mut self, pane: Pane, physical_size: PhysicalSize, dpi: u32) {
        let Some(instance) = self.settings_app.pane_mut(pane) else {
            return;
        };
        if let Err(error) = instance.resize(physical_size, dpi) {
            self.note_render_failure("settings resize failed", &error);
            return;
        }
        instance.follow_own_icon(&self.render_device);
        self.draw_pane(pane);
        if matches!(pane, Pane::Converter | Pane::ModulesHistory) {
            self.reanchor_converter_tip();
        }
    }

    /// The person finished moving or sizing a settings or editor window: its
    /// button goes to the bar of the screen it is on now.
    pub(super) fn on_settings_moved(&mut self) {
        for pane in Pane::ALL {
            self.sync_pane(pane);
        }
        self.reanchor_converter_tip();
        self.refresh_window_lists();
    }

    /// Keep the hidden system caret at the caret of the field being typed
    /// in, in the window acting, so an input method's windows and the
    /// Magnifier follow it. A thread has one caret.
    pub(super) fn place_system_caret(&self) {
        let Some(instance) = self.settings_app.pane(self.settings_app.acting) else {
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
