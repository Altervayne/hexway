//! The tray's pictures: each live icon's copy, decoded by the imagery worker
//! at the exact device size of the bar's screen, and re-inked there when it
//! is a dark grey glyph against the bar's surface. A picture is asked for
//! once per serial, size and ink; one that never decodes shows the hollow
//! hexagon from then on. When one the tray asked for arrives, what draws the
//! tray draws again, and it lands for the icon that asked (see
//! `picture_upkeep`); one the device could not take is asked for again.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::super::AppState;
use super::super::imagery::Priority;
use super::super::imagery_work::{ImageryJob, ImageryWork};
use super::cell_id;
use crate::render::DpiScale;
use crate::render::theme::{Palette, Rgb8};
use crate::tray::{TrayPicture, relative_luminance};
use crate::ui::tray_picture_key;

/// How many pictures that never read are remembered.
const UNREADABLE_KEPT: usize = 64;

/// The picture under `key` is no longer asked for: whether it was.
fn answered(asked: &mut Vec<u64>, key: u64) -> bool {
    let before = asked.len();
    asked.retain(|held| *held != key);
    before != asked.len()
}

/// The ink a dark tray glyph is drawn in on `palette`, as `0xRRGGBB`.
pub(super) fn tray_ink(palette: &Palette) -> u32 {
    let ink = Rgb8::from_color(palette.text_primary);
    u32::from(ink.red) << 16 | u32::from(ink.green) << 8 | u32::from(ink.blue)
}

impl AppState {
    /// Ask for every tray picture the bar at `index` draws that the device
    /// does not hold and no request is out for, and, where the bar has an ink
    /// of its own, the same pictures for the face, the banners and a drag.
    pub(super) fn request_tray_pictures(&mut self, index: usize) {
        let Some(bar) = self.bars.get(index) else {
            return;
        };
        let wanted = bar.bar.wanted_tray_pictures(DpiScale::from_dots_per_inch(bar.dpi));
        let (palette, bar_palette) = (self.settings.palette, self.settings.bar_palette);
        let ink = tray_ink(&palette);
        if ink != tray_ink(&bar_palette) {
            let inked = wanted.iter().map(|(serial, pixels, _)| (*serial, *pixels, tray_picture_key(*serial, *pixels, ink)));
            self.request_pictures_of(index, inked.collect(), &palette);
        }
        self.request_pictures_of(index, wanted, &bar_palette);
    }

    /// Ask for the tray pictures in `wanted`, as `(serial, pixels, key)`, to
    /// be drawn on `palette`; none without a bar at `index`.
    pub(super) fn request_pictures_of(&mut self, index: usize, wanted: Vec<(u64, u32, u64)>, palette: &Palette) {
        if index >= self.bars.len() {
            return;
        }
        let channel = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
        let ink = (channel(palette.text_primary.red), channel(palette.text_primary.green), channel(palette.text_primary.blue));
        let surface = relative_luminance(palette.surface_base.red, palette.surface_base.green, palette.surface_base.blue);
        for (serial, pixels, key) in wanted {
            if self.render_device.holds_image(key) || self.tray.asked.contains(&key) {
                continue;
            }
            let copy = self.tray.live.icons.iter().find(|icon| icon.picture_serial == serial).and_then(|icon| match &icon.picture {
                TrayPicture::Copied(copy) => Some((cell_id(icon.key), Arc::clone(copy))),
                TrayPicture::Unavailable => None,
            });
            let (Some((icon, copy)), Some(imagery)) = (copy, &mut self.workers.imagery) else {
                continue;
            };
            let job = ImageryJob { key, work: ImageryWork::TrayPicture { copy, pixels, ink, surface, icon, serial } };
            if imagery.ask(job, Priority::Bar) {
                self.tray.asked.push(key);
                self.note_tray_request(icon, serial, key);
            }
        }
    }

    /// The picture `job` asked for is on the device: it lands for the icon
    /// that asked, whatever that icon shows by now. Returns whether the tray
    /// asked for it, so what draws the tray draws again.
    pub(in crate::app::state) fn tray_picture_arrived(&mut self, job: &ImageryJob) -> bool {
        if !answered(&mut self.tray.asked, job.key) {
            return false;
        }
        if let ImageryWork::TrayPicture { icon, serial, .. } = job.work {
            self.land_tray_picture(icon, serial, job.key);
        }
        true
    }

    /// A tray picture under `key` came while the device could not take it:
    /// the tray asks for it again with its bar's next layout.
    pub(in crate::app::state) fn tray_picture_not_taken(&mut self, key: u64) {
        answered(&mut self.tray.asked, key);
    }

    /// The device was made again and holds no picture: ask again for the
    /// tray's and the badges' pictures.
    pub(in crate::app::state) fn request_pictures_again(&mut self) {
        if let Some(index) = self.tray_bar() {
            self.request_tray_pictures(index);
        }
        self.request_overlay_pictures();
    }

    /// The tray picture of `serial` never decodes: its icon shows the hollow
    /// hexagon. Returns whether the tray asked for it.
    pub(in crate::app::state) fn tray_picture_refused(&mut self, key: u64, serial: u64) -> bool {
        if !answered(&mut self.tray.asked, key) {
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::answered;

    #[test]
    fn a_picture_answered_is_no_longer_asked_for_and_only_once() {
        let mut asked = vec![4, 7, 9];
        assert!(answered(&mut asked, 7));
        assert_eq!(asked, [4, 9], "free to be asked for again");
        assert!(!answered(&mut asked, 7));
        assert!(!answered(&mut asked, 5), "never asked");
    }
}
