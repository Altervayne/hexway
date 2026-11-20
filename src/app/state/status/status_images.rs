//! The pictures the status side shows: a session's art, decoded by the
//! imagery worker from the bytes the player gave, for the exact pixel size
//! of each box it fills, and the players' and apps' icons, asked for as any
//! icon is. When one the status side asked for arrives, the bars and the
//! open panel draw again. Art lives in memory only, under keys of its own.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::super::AppState;
use super::super::imagery::Priority;
use super::super::imagery_work::{ImageryJob, ImageryWork};
use crate::ui::StatusImage;

/// How many refused pictures are remembered.
const REFUSED_KEPT: usize = 32;

impl AppState {
    /// Ask the imagery worker for every picture in `wanted` the device does
    /// not hold and no request is out for.
    pub(super) fn request_status_images(&mut self, wanted: Vec<StatusImage>) {
        let mut icons = Vec::new();
        for image in wanted {
            match image {
                StatusImage::Icon(request) => {
                    let known = self.render_device.holds_image(request.key) || self.status.asked.contains(&request.key);
                    if !known {
                        self.status.asked.push(request.key);
                        icons.push(request);
                    }
                }
                StatusImage::Art { key, art, pixels } => self.request_art(key, art, pixels),
            }
        }
        if !icons.is_empty() {
            self.request_icons(icons);
        }
    }

    /// Ask for the art keyed `art`, decoded for a `pixels` square box and
    /// kept under `key`.
    fn request_art(&mut self, key: u64, art: u64, pixels: u32) {
        let known = self.render_device.holds_image(key)
            || self.status.refused.contains(&key)
            || self.status.asked.contains(&key);
        if known {
            return;
        }
        let bytes = self
            .status
            .shown
            .media
            .sessions()
            .iter()
            .filter_map(|session| session.art.as_ref())
            .find(|held| held.key == art)
            .map(|held| Arc::clone(&held.bytes));
        let (Some(bytes), Some(imagery)) = (bytes, &mut self.workers.imagery) else {
            return;
        };
        let job = ImageryJob {
            key,
            work: ImageryWork::Art { bytes, pixels },
        };
        if imagery.ask(job, Priority::Bar) {
            self.status.asked.push(key);
        }
    }

    /// A picture under `key` will not come: art that cannot be decoded is
    /// not asked for again while its session lasts. Returns as
    /// `status_image_arrived`.
    pub(in crate::app::state) fn status_image_refused(&mut self, key: u64) -> bool {
        if self.status.asked.contains(&key) {
            if self.status.refused.len() >= REFUSED_KEPT {
                self.status.refused.remove(0);
            }
            self.status.refused.push(key);
        }
        self.status_image_arrived(key)
    }

    /// Whether the status side asked for the picture under `key`, which the
    /// bars draw.
    pub(in crate::app::state) fn status_asked(&self, key: u64) -> bool {
        self.status.asked.contains(&key)
    }

    /// A picture under `key` arrived or will not come: when the status side
    /// asked for it, the bars and the open panel draw again. Returns whether
    /// it did.
    pub(in crate::app::state) fn status_image_arrived(&mut self, key: u64) -> bool {
        let before = self.status.asked.len();
        self.status.asked.retain(|asked| *asked != key);
        if self.status.asked.len() == before {
            return false;
        }
        if self.status_flyout.visible {
            self.status_flyout.handle.invalidate_all();
        }
        true
    }
}
