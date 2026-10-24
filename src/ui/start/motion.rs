//! Start's motion bookkeeping between frames: what moved since the last scene
//! (an open, a key, a page flip, the hover, the power menu) and what the next
//! scene animates rather than only sets. The scene itself is built in `layers`.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::render::{LogicalRect, MotionScale};
use crate::ui::glyphs::LoadingBoxes;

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
    /// The page's content showed in the last scene: results and All apps
    /// paint it empty, so it paints again as it comes back.
    pub(super) page_shown: bool,
    /// A flip to animate in the next scene, and its direction.
    pub(super) flip: Option<bool>,
    /// The outgoing page's resting place, while it lingers invisible.
    pub(super) old_page: Option<LogicalRect>,
    pub(super) veil_slot: usize,
    pub(super) veil: Option<Veil>,
    pub(super) old_veil: Option<Veil>,
    pub(super) veil_changed: bool,
    /// The next scene puts the veil where it now is, with no fade.
    pub(super) veil_snap: bool,
    pub(super) menu_dirty: bool,
    pub(super) menu_opened: bool,
    /// Tiles sliding to new places, until the reflow ends.
    pub(super) reflow: Vec<ReflowTile>,
    pub(super) reflow_until: Option<Instant>,
    /// A reflow to start in the next scene.
    pub(super) reflow_started: bool,
    /// The overlay (a folder's panel) opened, to fade in.
    pub(super) overlay_opened: bool,
    pub(super) overlay_dirty: bool,
    /// A flight home to start in the next scene.
    pub(super) flight_started: bool,
    /// The icon boxes waiting for their images, and their spinners.
    pub(super) loading: LoadingBoxes,
    /// The merge hold whose trace is drawing: when it began, and which of
    /// the two sets of trace layers draws it, so a hold begun again starts
    /// its trace over on fresh layers.
    pub(super) trace: Option<(Instant, bool)>,
}

/// A tile sliding from where it was drawn to where it is now, on the page or
/// in the tab a panel shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ReflowTile {
    pub(super) item: super::drag::Spot,
    pub(super) from: LogicalRect,
    pub(super) to: LogicalRect,
}

/// Where a veil sits and how strong it is, and whether it veils a tile of
/// an open group, above the group's panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Veil {
    pub(super) bounds: LogicalRect,
    pub(super) radius: f32,
    pub(super) on_plate: bool,
    pub(super) in_group: bool,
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
            page_shown: false,
            flip: None,
            old_page: None,
            veil_slot: 0,
            veil: None,
            old_veil: None,
            veil_changed: false,
            veil_snap: false,
            menu_dirty: false,
            menu_opened: false,
            reflow: Vec::new(),
            reflow_until: None,
            reflow_started: false,
            overlay_opened: false,
            overlay_dirty: false,
            flight_started: false,
            loading: LoadingBoxes::default(),
            trace: None,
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
        self.reflow.clear();
        self.reflow_until = None;
    }

    /// Slide `tiles` until `until`; with none, any reflow under way ends.
    pub(super) fn start_reflow(&mut self, tiles: Vec<ReflowTile>, until: Instant) {
        if tiles.is_empty() {
            return;
        }
        self.reflow = tiles;
        self.reflow_until = Some(until);
        self.reflow_started = true;
        self.page_dirty = true;
    }

    /// End a reflow whose time is up.
    pub(super) fn end_reflow_by(&mut self, now: Instant) {
        if self.reflow_until.is_some_and(|until| now >= until) {
            self.reflow.clear();
            self.reflow_until = None;
            self.page_dirty = true;
        }
    }

    pub(super) fn overlay_changed(&mut self, opened: bool) {
        self.overlay_dirty = true;
        self.overlay_opened |= opened;
    }

    pub(super) fn key_pressed(&mut self) {
        self.caret_generation += 1;
    }

    /// The current page's content changed where it stands.
    pub(super) fn page_changed_in_place(&mut self) {
        self.page_dirty = true;
    }

    /// Whether the page's content shows in this scene; coming back from
    /// results or All apps, it paints again.
    pub(super) fn page_shows(&mut self, shown: bool) {
        self.page_dirty |= shown && !self.page_shown;
        self.page_shown = shown;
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
    /// What sits under the pointer moved, not the pointer: the next scene
    /// puts the veil there at once, and the one it leaves goes with no fade.
    pub(super) fn snap_veil(&mut self) {
        self.veil_snap = true;
    }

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
