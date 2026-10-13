//! The tray's pictures: each live icon's copy, decoded by the imagery worker
//! at the exact device size of the bar's screen, and re-inked there when it
//! is a dark grey glyph against the bar's surface. A picture is asked for
//! once per serial, size and ink; one that never decodes shows the hollow
//! hexagon from then on. When one the tray asked for arrives, its bar draws
//! again.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::super::AppState;
use super::super::imagery_work::{ImageryJob, ImageryWork};
use crate::render::DpiScale;
use crate::tray::{TrayPicture, relative_luminance};

/// How many pictures that never read are remembered.
const UNREADABLE_KEPT: usize = 64;

impl AppState {
    /// Ask for every tray picture the bar at `index` draws that the device
    /// does not hold and no request is out for.
    pub(super) fn request_tray_pictures(&mut self, index: usize) {
        let Some(bar) = self.bars.get(index) else {
            return;
        };
        let wanted = bar.bar.wanted_tray_pictures(DpiScale::from_dots_per_inch(bar.dpi));
        self.request_pictures_of(index, wanted);
    }

    /// Ask for the tray pictures in `wanted`, as `(serial, pixels, key)`, for
    /// the bar at `index`'s colours.
    pub(super) fn request_pictures_of(&mut self, index: usize, wanted: Vec<(u64, u32, u64)>) {
        if index >= self.bars.len() {
            return;
        }
        let palette = self.settings.palette;
        let channel = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
        let ink = (channel(palette.text_primary.red), channel(palette.text_primary.green), channel(palette.text_primary.blue));
        let surface = relative_luminance(palette.surface_base.red, palette.surface_base.green, palette.surface_base.blue);
        for (serial, pixels, key) in wanted {
            if self.render_device.holds_image(key) || self.tray.asked.contains(&key) {
                continue;
            }
            let copy = self.tray.live.icons.iter().find(|icon| icon.picture_serial == serial).and_then(|icon| match &icon.picture {
                TrayPicture::Copied(copy) => Some(Arc::clone(copy)),
                TrayPicture::Unavailable => None,
            });
            let (Some(copy), Some(imagery)) = (copy, &self.workers.imagery) else {
                continue;
            };
            let job = ImageryJob { key, work: ImageryWork::TrayPicture { copy, pixels, ink, surface, serial } };
            if imagery.worker.request(job) {
                self.tray.asked.push(key);
            }
        }
    }

    /// A tray picture under `key` arrived: its bar draws again. Returns
    /// whether the tray asked for it.
    pub(in crate::app::state) fn tray_picture_arrived(&mut self, key: u64) -> bool {
        let before = self.tray.asked.len();
        self.tray.asked.retain(|asked| *asked != key);
        before != self.tray.asked.len()
    }

    /// The tray picture of `serial` never decodes: its icon shows the hollow
    /// hexagon. Returns whether the tray asked for it.
    pub(in crate::app::state) fn tray_picture_refused(&mut self, key: u64, serial: u64) -> bool {
        if !self.tray_picture_arrived(key) {
            return false;
        }
        if self.tray.unreadable.len() >= UNREADABLE_KEPT {
            self.tray.unreadable.remove(0);
        }
        self.tray.unreadable.push(serial);
        self.refresh_tray();
        true
    }
}
