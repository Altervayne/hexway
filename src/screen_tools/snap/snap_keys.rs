//! What Hexsnap's keys and bar ask of its tool: Esc lets go of what the tool
//! holds before the session hears it, Space drops a corner, Tab and the
//! digits change the mode, V flips the kind, and the Delay menu opens,
//! closes and chooses. A new mode or kind starts afresh at the pointer. Page
//! Up and Page Down step through the levels (`box_steps`).

// -- Crate Imports --
use super::box_steps::LitLevel;
use super::capture_kinds::{Desk, SnapAction, SnapKind, SnapMode};
use super::selection::{drawn, rect_between};
use super::snap_tool::SnapTool;

impl SnapTool {
    /// Esc: the Delay menu closes, a dropped corner goes, a held area is let
    /// go, in that order. Returns whether one was; with none, Esc is the
    /// session's.
    pub fn cancel<Pixels: AsRef<[u8]>>(&mut self, desk: Desk<'_, Pixels>) -> bool {
        if std::mem::take(&mut self.menu) {
            self.countdown_edit = None;
            return true;
        }
        if self.anchor.take().is_none() && !std::mem::take(&mut self.held) {
            return false;
        }
        (self.shown, self.grip) = (None, None);
        if let Some(at) = self.pointer {
            self.aim(at, desk);
        }
        true
    }

    /// Space with nothing held: drop a corner at the pointer. Returns whether
    /// one was dropped.
    pub fn anchor_here(&mut self) -> bool {
        let draws = matches!(self.mode, SnapMode::Region | SnapMode::Text);
        let free = draws && self.drag.is_none() && self.anchor.is_none() && !self.held;
        let Some(at) = self.pointer.filter(|_| free) else {
            return false;
        };
        self.anchor = Some(at);
        self.shown = Some(drawn(rect_between(at, at), Vec::new()));
        true
    }

    /// Choose `mode`. Returns whether it changed.
    pub fn set_mode<Pixels: AsRef<[u8]>>(&mut self, mode: SnapMode, desk: Desk<'_, Pixels>) -> bool {
        if mode == self.mode || !self.can_choose(mode) || self.drag.is_some() {
            return false;
        }
        self.mode = mode;
        self.restart(desk);
        true
    }

    /// Tab, forward, and Shift+Tab: the next mode that can be taken, round
    /// the list.
    pub fn cycle_mode<Pixels: AsRef<[u8]>>(&mut self, forward: bool, desk: Desk<'_, Pixels>) -> bool {
        let choosable: Vec<SnapMode> = self.modes().into_iter().filter(|mode| self.can_choose(*mode)).collect();
        let place = choosable.iter().position(|mode| *mode == self.mode).unwrap_or(0);
        let count = choosable.len();
        let next = if forward { (place + 1) % count } else { (place + count - 1) % count };
        self.set_mode(choosable[next], desk)
    }

    /// A digit: the mode at that place on the bar, from 1.
    pub fn mode_at<Pixels: AsRef<[u8]>>(&mut self, place: usize, desk: Desk<'_, Pixels>) -> bool {
        let modes = self.modes();
        match place.checked_sub(1).and_then(|index| modes.get(index)) {
            Some(mode) => self.set_mode(*mode, desk),
            None => false,
        }
    }

    /// Photo or Video, when it can be taken; a mode the new kind lacks
    /// becomes Region. Returns whether it changed.
    pub fn set_kind<Pixels: AsRef<[u8]>>(&mut self, kind: SnapKind, desk: Desk<'_, Pixels>) -> bool {
        if kind == self.kind || !self.can_take(kind) || self.drag.is_some() {
            return false;
        }
        self.kind = kind;
        if !self.can_choose(self.mode) {
            self.mode = SnapMode::Region;
        }
        self.restart(desk);
        true
    }

    /// V: the other kind.
    pub fn flip_kind<Pixels: AsRef<[u8]>>(&mut self, desk: Desk<'_, Pixels>) -> bool {
        let other = if self.kind == SnapKind::Photo { SnapKind::Video } else { SnapKind::Photo };
        self.set_kind(other, desk)
    }

    /// The Delay button: open its menu, or close it. Video has none, and a
    /// held area's bar has none.
    pub fn toggle_menu(&mut self) {
        (self.menu, self.more) = (!self.menu_open() && self.kind == SnapKind::Photo && !self.held, false);
    }

    /// A delay chosen from the menu: none stays open, any other asks to wait.
    pub fn choose_delay(&mut self, seconds: u8) -> SnapAction {
        (self.menu, self.delay) = (false, seconds);
        if seconds > 0 && self.kind == SnapKind::Photo { SnapAction::Delay(seconds) } else { SnapAction::Redraw }
    }

    /// Start afresh at the pointer: nothing dropped, held or lit.
    fn restart<Pixels: AsRef<[u8]>>(&mut self, desk: Desk<'_, Pixels>) {
        (self.anchor, self.held, self.menu, self.levels, self.shown) = (None, false, false, None, None);
        (self.lit, self.grip) = (LitLevel::default(), None);
        if let Some(at) = self.pointer {
            self.aim(at, desk);
        }
    }
}
