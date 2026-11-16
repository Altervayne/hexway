//! What taking the lit or drawn area does. A video's area, and a still's in
//! Region or Text, is held first, with its handles, for the arrows and the
//! pointer to adjust; taking it again (Enter, a double click, the bar's
//! button) records it, takes it or reads it. A still of a window, a screen
//! or every screen is taken at once. A double click is told here from the
//! Windows setting it is handed (`DoubleClick`).

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::session::frame_set::{VirtualPoint, VirtualRect};
use super::capture_kinds::{SnapAction, SnapKind, SnapMode, SnapStage};
use super::selection::{Taken, is_empty};
use super::snap_tool::SnapTool;

/// How near in time and in place two clicks are to make a double click, as
/// the system sets it: the time between them, and the width and height in
/// pixels of the rectangle round the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoubleClick {
    pub within: Duration,
    pub apart: (i32, i32),
}

impl SnapTool {
    /// Take what is lit or drawn: Enter, a click, a drag's release, the bar's
    /// button. Nothing held and an area that is held first (see the module):
    /// it is held. A held area is taken as it now stands.
    pub fn take_shown(&mut self) -> SnapAction {
        let idle = self.drag.is_none() && self.grip.is_none();
        let Some(shown) = self.shown.as_ref().filter(|shown| !is_empty(shown.area) && idle) else {
            return SnapAction::Nothing;
        };
        let (area, taken) = (shown.area, shown.taken);
        if self.held {
            return self.confirm(area);
        }
        if self.holds_first() {
            // The click that holds is never the first of a double click.
            (self.held, self.anchor, self.menu, self.last_click) = (true, None, false, None);
            return SnapAction::HoldArea(area);
        }
        match taken {
            Taken::AllScreens => SnapAction::Capture(None),
            _ => SnapAction::Capture(Some(area)),
        }
    }

    /// Whether an area is held before it is taken: always for a video, and in
    /// Region and Text for a still, where the area can be a few pixels off.
    fn holds_first(&self) -> bool {
        self.kind == SnapKind::Video || matches!(self.mode, SnapMode::Region | SnapMode::Text)
    }

    /// The held `area`, taken as its kind and mode take it.
    fn confirm(&self, area: VirtualRect) -> SnapAction {
        match (self.kind, self.mode) {
            (SnapKind::Video, _) => SnapAction::Record(area),
            (_, SnapMode::Text) => SnapAction::Recognize(area),
            _ => SnapAction::Capture(Some(area)),
        }
    }

    /// Where the overlay stands while an area is held.
    pub(super) fn held_stage(&self) -> SnapStage {
        match (self.kind, self.mode) {
            (SnapKind::Video, _) => SnapStage::HeldVideo,
            (_, SnapMode::Text) => SnapStage::HeldText,
            _ => SnapStage::HeldPhoto,
        }
    }

    /// A click at `at`, heard at `now`: noted, and whether it is the second of
    /// a double click on a held still's area, which takes it. A click while a
    /// menu is open, or while a handle is being dragged, never is.
    pub fn clicked_again(&mut self, at: VirtualPoint, now: Instant, rule: DoubleClick) -> bool {
        let first = self.last_click.replace((at, now));
        let inside = self.held_area().is_some_and(|area| area.contains(at));
        if !inside || self.kind != SnapKind::Photo || self.menu || self.grip.is_some() {
            return false;
        }
        let near = |(before, then): (VirtualPoint, Instant)| {
            now.saturating_duration_since(then) <= rule.within
                && (at.x - before.x).abs() <= rule.apart.0 / 2
                && (at.y - before.y).abs() <= rule.apart.1 / 2
        };
        first.is_some_and(near)
    }
}
