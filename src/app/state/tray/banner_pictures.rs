//! The tray pictures Hexway's balloon banners draw: which serials they hold,
//! so none leaves the device while a banner shows it, and a banner drawn
//! again in place, never moved or resized, when its picture lands.

// -- Crate Imports --
use super::super::AppState;
use crate::render::Color;

impl AppState {
    /// The serials of the pictures the banners draw.
    pub(in crate::app::state) fn banner_serials(&self) -> Vec<u64> {
        self.tray.balloons.windows.iter().filter_map(|shown| shown.banner.picture_serial()).collect()
    }

    /// Draw again, in place, each banner whose picture is one of `serials`.
    pub(in crate::app::state) fn redraw_banners(&mut self, serials: &[u64]) {
        let (device, palette) = (&self.render_device, self.settings.palette);
        let mut failed = None;
        let landed = |serial: Option<u64>| serial.is_some_and(|serial| serials.contains(&serial));
        for shown in self.tray.balloons.windows.iter_mut().filter(|shown| landed(shown.banner.picture_serial())) {
            let banner = &mut shown.banner;
            if let Err(error) = shown.surface.draw(device, Color::TRANSPARENT, |context| banner.draw(context, &palette)) {
                failed = Some(error);
            }
        }
        if let Some(error) = failed {
            self.note_render_failure("balloon banner draw failed", &error);
        }
    }
}
