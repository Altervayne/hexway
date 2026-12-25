//! Placing the balloon banners: every banner at the main bar's end corner,
//! the newest nearest the bar, a new one coming in from the bar and a
//! restacked one taking its place at once, each drawn.

// -- Crate Imports --
use crate::app::state::AppState;
use crate::app::state::bar_stand::clear_of_docks;
use crate::app::state::start_lifecycle::toward_bar;
use crate::app::state::status::banner_placement;
use crate::platform::PhysicalSize;
use crate::render::{Color, DpiScale, Presence};
use crate::ui::motion::CHIP;

/// The banners' gap from the bar and from each other, in DIPs, past the
/// room their windows keep for the shadow.
const GAP: f32 = 8.0;
const SHADOW_ROOM: f32 = 8.0;

impl AppState {
    /// Place every banner at the main bar's end corner, the newest nearest
    /// the bar, and draw it.
    pub(in crate::app::state) fn restack_banners(&mut self) {
        let Some(bar) = self.tray_bar().and_then(|index| self.bars.get(index)) else {
            return;
        };
        let (edge, bounds, dpi) = (bar.spec.edge, bar.band(), bar.dpi);
        let work_area = clear_of_docks(&self.bars, bar.monitor_bounds, bar.work_area_beside());
        let scale = DpiScale::from_dots_per_inch(dpi);
        let gap = scale.logical_to_physical(GAP - SHADOW_ROOM);
        let order: Vec<u64> = self.tray.balloons.stack.shown().iter().rev().map(|banner| banner.icon).collect();
        let (device, palette, motion) = (&self.render_device, self.settings.palette, self.motion_scale);
        let entry = Presence::ShowFrom { offset: toward_bar(Some(edge), CHIP.enter_distance()), timing: CHIP.enter };
        let measure = device.text_core().measure_context();
        let mut stacked = 0;
        let mut failed = None;
        for icon in order {
            let Some(shown) = self.tray.balloons.windows.iter_mut().find(|shown| shown.icon == icon) else {
                continue;
            };
            let (width, height) = shown.banner.window_size(&measure);
            let size = (scale.logical_to_physical(width), scale.logical_to_physical(height));
            let placement = banner_placement((edge, bounds, work_area), size, (gap, stacked));
            stacked += size.1 - scale.logical_to_physical(SHADOW_ROOM * 2.0 - GAP);
            shown.handle.move_to(placement);
            let pixels = PhysicalSize { width: size.0.max(1) as u32, height: size.1.max(1) as u32 };
            let banner = &mut shown.banner;
            // A banner showing anew comes in from the bar; one restacked
            // takes its place at once.
            let entering = !std::mem::replace(&mut shown.entered, true);
            let drawn = shown
                .surface
                .resize(pixels, dpi)
                .and_then(|()| if entering { shown.surface.set_presence(entry, motion) } else { Ok(()) })
                .and_then(|()| shown.surface.draw(device, Color::TRANSPARENT, |context| banner.draw(context, &palette)));
            match drawn {
                Ok(()) => shown.window.show(),
                Err(error) => failed = Some(error),
            }
        }
        if let Some(error) = failed {
            self.note_render_failure("balloon banner draw failed", &error);
        }
    }
}
