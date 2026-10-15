//! What a bar's badges share with the application: whether Windows' own
//! switch hides overlays, whether the person presents, whether motion is
//! off, and the second's place an unknown length steps to. A new progress
//! value repaints the bar only when a lane it shows draws differently at the
//! bar's scale, and the clock's tick repaints it only while a lane of
//! unknown length shows and moves.

// -- Std Imports --
use std::cell::Cell;

// -- Crate Imports --
use super::Bar;
use super::layout::PlacedElement;
use super::window_list::{
    BadgeLook, LaneState, ProgressShown, SlotBadge, WindowChild, WindowListView, WindowSlot, button_lane, lane_matches,
    member_lane, wide_lane,
};
use crate::render::DpiScale;
use crate::ui::status::AttentionShown;

/// A bar's badge state.
#[derive(Default)]
pub(super) struct BadgeState {
    overlays_hidden: bool,
    presenting: bool,
    pub(super) motion_off: Cell<bool>,
    step: Cell<u8>,
    /// The scale the bar last drew at.
    pub(super) scale: Cell<Option<DpiScale>>,
}

impl Bar {
    /// Windows' "Show badges on taskbar apps" is off: overlays hide.
    pub fn set_overlays_hidden(&mut self, hidden: bool) -> bool {
        let changed = self.badges.overlays_hidden != hidden;
        self.badges.overlays_hidden = hidden;
        changed && self.shows_badge(|badge| badge.overlay.is_some())
    }

    /// The person presents: unknown lengths stand still.
    pub fn set_presenting(&mut self, presenting: bool) -> bool {
        let changed = self.badges.presenting != presenting;
        self.badges.presenting = presenting;
        changed && self.shows_badge(|badge| badge.progress.is_some_and(|progress| progress.state == LaneState::Unknown))
    }

    /// What the badges draw with now.
    pub(super) fn badge_look(&self) -> BadgeLook {
        let attention = self.status.attention;
        BadgeLook {
            overlays: !self.badges.overlays_hidden && attention.shows_badge_corner(),
            still: self.badges.motion_off.get() || self.badges.presenting || attention != AttentionShown::Full,
            step: self.badges.step.get(),
        }
    }

    /// The clock reached `second`: whether a lane of unknown length shows and
    /// moves to another place.
    pub(super) fn badge_tick(&self, second: u8) -> bool {
        let step = second % 4;
        if self.badges.step.replace(step) == step || self.badge_look().still {
            return false;
        }
        self.window_elements().any(|element| {
            let unknown = |badge: &SlotBadge| badge.progress.is_some_and(|progress| progress.state == LaneState::Unknown);
            self.drawn_badge(element).as_ref().is_some_and(unknown)
        })
    }

    /// Whether any button or row laid out last shows a badge `wanted` takes.
    fn shows_badge(&self, wanted: impl Fn(&SlotBadge) -> bool) -> bool {
        self.window_elements().any(|element| self.drawn_badge(element).as_ref().is_some_and(&wanted))
    }

    /// The badge a laid-out element draws: its slot's, or its row's; a
    /// window's row under its app draws no lane.
    fn drawn_badge(&self, element: &PlacedElement) -> Option<SlotBadge> {
        let key = element.path.item;
        if self.window_list.is_placeholder(key) {
            return None;
        }
        match self.window_list.child(key) {
            Some((_, child)) if child.member.is_some() => Some(child.badge),
            Some((_, child)) => Some(SlotBadge { progress: None, ..child.badge }),
            None => self.window_list.slot(key).filter(|slot| slot.hive.is_none()).map(|slot| slot.badge),
        }
    }

    /// Whether `view` differs from what shows only in progress values that
    /// draw the same lanes here.
    pub(super) fn only_lanes_alike(&self, view: &WindowListView) -> bool {
        let shown = self.window_list.shown();
        if view.buttons != shown.buttons || view.slots.len() != shown.slots.len() || view.slots == shown.slots {
            return false;
        }
        let titles = self.titles_drawn();
        view.slots.iter().zip(&shown.slots).all(|(fresh, old)| {
            fresh.key == old.key
                && self.lane_alike(fresh.key, fresh.badge.progress, old.badge.progress)
                && fresh.children.len() == old.children.len()
                && fresh.children.iter().zip(&old.children).all(|(child, was)| {
                    child.key == was.key && self.lane_alike(child.key, child.badge.progress, was.badge.progress)
                })
                && without_progress(fresh, titles) == without_progress(old, titles)
        })
    }

    /// Whether `fresh` and `old` progress draw the same lane on the element
    /// with `key`; any progress on one not laid out draws nothing.
    fn lane_alike(&self, key: u64, fresh: Option<ProgressShown>, old: Option<ProgressShown>) -> bool {
        let (Some(fresh), Some(old)) = (fresh, old) else {
            return fresh == old;
        };
        let Some(element) = self.window_elements().find(|element| element.path.item == key) else {
            return true;
        };
        let Some(scale) = self.badges.scale.get() else {
            return fresh == old;
        };
        let pixels = if let Some((_, child)) = self.window_list.child(key) {
            if child.member.is_none() {
                return true;
            }
            member_lane(element.visual, scale).pixels
        } else if self.spec.is_wide() {
            wide_lane(element.visual, scale).pixels
        } else {
            button_lane(element.visual, self.spec.edge, self.layout.list_labelled, scale).pixels
        };
        let look = self.badge_look();
        lane_matches((fresh, old), pixels, scale, look.step, look.still)
    }
}

/// `slot` with no progress on it or its rows, and no title unless
/// `titles` are drawn.
fn without_progress(slot: &WindowSlot, titles: bool) -> WindowSlot {
    let clear = |badge: SlotBadge| SlotBadge { progress: None, ..badge };
    let children = slot.children.iter().map(|child| WindowChild { badge: clear(child.badge), ..child.clone() }).collect();
    let label = if titles { slot.label.clone() } else { String::new() };
    WindowSlot { badge: clear(slot.badge), children, label, ..slot.clone() }
}
