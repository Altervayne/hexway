//! Start's app-level upkeep: the rows the main screen gives it, drawing it on
//! demand, the motion Windows allows, and a resize that reaches its windows
//! outside an open.

// -- Crate Imports --
use super::AppState;
use super::magnify::magnify_rest;
use super::start_frame::main_rows;
use super::surface_exit::SurfaceId;
use crate::app::status::effective_motion;
use crate::platform::{
    PhysicalSize, WindowHandle, animations_enabled, caret_blink_half_period, contrast_theme_on, enumerate_monitors,
};

impl AppState {
    /// Read the rows the main screen gives Start again, from its work area
    /// as the bars now leave it.
    pub(super) fn refresh_start_rows(&mut self) {
        let Ok(monitors) = enumerate_monitors() else {
            return;
        };
        if let Some(main) = monitors.iter().find(|monitor| monitor.is_primary) {
            self.start.main_rows = main_rows(main.work_area, main.dpi);
        }
    }

    /// Draw Start now, when it is on screen.
    pub(super) fn draw_start_now(&mut self) {
        if !self.start.visible || self.render_device_lost {
            return;
        }
        if let Err(error) = self.draw_start_frame() {
            self.note_render_failure("Start draw failed", &error);
        }
    }

    /// Read what Windows says about motion, animations on or off, the caret's
    /// blink and a contrast theme, under what the motion setting asks: Reduced keeps the
    /// fades Windows allows and moves nothing, Off stops it, and so does
    /// energy saver when the person wants Hexway calmer then. An open Settings
    /// window says what that does to a dock's icons.
    pub(super) fn read_motion_settings(&mut self) {
        let effective = &self.settings.effective;
        let calm = effective.personality.calm_on_saver && self.status.power.energy_saver();
        let (animates, software) = (animations_enabled(), self.render_device.uses_software_renderer());
        self.motion_scale = effective_motion(effective.motion, animates, calm);
        self.caret_blink = caret_blink_half_period();
        let rest = magnify_rest(animates, calm, contrast_theme_on(), software);
        let said = std::mem::replace(&mut self.magnify_rest, rest) == rest;
        // The size a dock's icons grow to is asked for with the lists.
        if self.follow_magnify() {
            self.refresh_window_lists();
        }
        if !said {
            self.refresh_settings_window();
        }
        // Filter Keys says how long a chord key may be held in silence.
        if self.win_key.is_some() {
            self.sync_win_key_hook();
        }
    }

    /// A resize reached Start or its shadow outside an open: only the
    /// surface follows, at Start's own scale. A new scale mid-exit ends the
    /// exit at once.
    pub(super) fn on_start_resize(&mut self, window: WindowHandle, physical_size: PhysicalSize, dpi: u32) {
        if self.start.closing && dpi != self.start.dpi {
            self.finish_exit(SurfaceId::Start);
            return;
        }
        let surface = if window == self.start.handle {
            &mut self.start.surface
        } else {
            &mut self.start.shadow_surface
        };
        if let Err(error) = surface.resize(physical_size, self.start.dpi) {
            self.note_render_failure("Start surface resize failed", &error);
        }
        if self.start.visible {
            window.invalidate_all();
        }
    }
}
