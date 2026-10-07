//! Start's motion bookkeeping between frames: what moved since the last scene
//! (an open, a key, a page flip, the hover, the power menu) and what the next
//! scene animates rather than only sets. The scene itself is built in `layers`.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::render::{LogicalRect, MotionScale};

/// Motion bookkeeping between frames.
#[derive(Debug)]
pub(super) struct Motion {
    pub(super) scale: MotionScale,
    pub(super) caret_blink: Option<Duration>,
    /// Bumped at every open: the sweep plays once per value.
    pub(super) open_generation: u64,
    /// Bumped at every key: the caret blinks from it.
    pub(super) caret_generation: u64,
    pub(super) caret_rect: Option<LogicalRect>,
    pub(super) page_slot: usize,
    pub(super) page_dirty: bool,
    /// A flip to animate in the next scene, and its direction.
    pub(super) flip: Option<bool>,
    /// The outgoing page's resting place, while it lingers invisible.
    pub(super) old_page: Option<LogicalRect>,
    pub(super) veil_slot: usize,
    pub(super) veil: Option<Veil>,
    pub(super) old_veil: Option<Veil>,
    pub(super) veil_changed: bool,
    pub(super) menu_dirty: bool,
    pub(super) menu_opened: bool,
}

/// Where a veil sits and how strong it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Veil {
    pub(super) bounds: LogicalRect,
    pub(super) radius: f32,
    pub(super) on_plate: bool,
}

impl Default for Motion {
    fn default() -> Motion {
        Motion {
            scale: MotionScale::Full,
            caret_blink: None,
            open_generation: 0,
            caret_generation: 0,
            caret_rect: None,
            page_slot: 0,
            page_dirty: true,
            flip: None,
            old_page: None,
            veil_slot: 0,
            veil: None,
            old_veil: None,
            veil_changed: false,
            menu_dirty: false,
            menu_opened: false,
        }
    }
}

impl Motion {
    pub(super) fn on_open(&mut self) {
        self.open_generation += 1;
        self.caret_generation += 1;
        self.page_dirty = true;
        self.flip = None;
        self.old_page = None;
        self.veil = None;
        self.old_veil = None;
    }

    pub(super) fn key_pressed(&mut self) {
        self.caret_generation += 1;
    }

    /// The current page's content changed where it stands.
    pub(super) fn page_changed_in_place(&mut self) {
        self.page_dirty = true;
    }

    pub(super) fn page_flipped(&mut self, forward: bool) {
        self.page_slot = 1 - self.page_slot;
        self.page_dirty = true;
        self.flip = Some(forward);
        self.veil = None;
    }

    pub(super) fn menu_changed(&mut self) {
        self.menu_dirty = true;
        self.menu_opened = true;
    }

    /// The menu's content changed where it stands.
    pub(super) fn menu_repaint(&mut self) {
        self.menu_dirty = true;
    }

    /// The control under the pointer now, as a veil, or none.
    pub(super) fn hover(&mut self, veil: Option<Veil>) {
        if veil != self.veil {
            if self.veil.is_some() {
                self.old_veil = self.veil;
                self.veil_slot = 1 - self.veil_slot;
            }
            self.veil = veil;
            self.veil_changed = true;
        }
    }
}
