//! Start's app-level upkeep: the rows the main screen gives it, drawing it on
//! demand, the motion Windows allows, and a resize that reaches its windows
//! outside an open.

// -- Crate Imports --
use super::AppState;
use super::start_frame::main_rows;
use super::surface_exit::SurfaceId;
use crate::app::status::effective_motion;
use crate::platform::{
    PhysicalSize, WindowHandle, animations_enabled, caret_blink_half_period, enumerate_monitors,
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
        let drawn = self.start.draw(
            &self.render_device,
            &self.settings.palette,
            self.motion_scale,
        );
        if let Err(error) = drawn {
            self.note_render_failure("Start draw failed", &error);
        }
    }

    /// Read what Windows says about motion, animations on or off, and the
    /// caret's blink, under what the motion setting asks: Reduced keeps the
    /// fades Windows allows and moves nothing, Off stops it, and so does
    /// energy saver when the person wants Hexway calmer then.
    pub(super) fn read_motion_settings(&mut self) {
        let effective = &self.settings.effective;
        let calm = effective.personality.calm_on_saver && self.status.power.energy_saver();
        self.motion_scale = effective_motion(effective.motion, animations_enabled(), calm);
        self.caret_blink = caret_blink_half_period();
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
