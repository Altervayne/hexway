//! What holds a centred group still, and when a change to its buttons lands.
//! On a centred bar Start itself moves as windows come and go, so the list
//! holds still while the pointer is anywhere over the bar, while Start, a
//! menu, the picker, a preview, a hive's card or a button drag hangs off the
//! group, and while a file is dragged over the bar. A change that adds or
//! takes away a button lands once the list has held still for 250 ms, never
//! more than a second after it first waited unless something holds the
//! group: a splash screen that blinks open and shut never moves Start, and a
//! window that keeps flickering cannot hold it off. Meanwhile a closed
//! window's button stays drawn and answers nothing, until the pointer comes
//! and leaves its place empty. A left-aligned bar keeps the list's own rule:
//! only the pointer over the list holds it, and a change lands at once.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::ui::bar::Bar;
use crate::ui::bar::window_list::WindowListView;

/// How long the list holds still before a change lands, and the longest a
/// change waits for that.
const SETTLE: Duration = Duration::from_millis(250);
const CEILING: Duration = Duration::from_secs(1);

/// What holds one bar's group, and the change waiting to land.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct GroupHold {
    pointer_over: bool,
    /// A menu, the picker, a preview or a hive's card from this bar.
    held_outside: bool,
    /// A file dragged from another app is over the bar.
    file_over: bool,
    /// When the waiting change first waited, and when the list last changed.
    settle: Option<(Instant, Instant)>,
}

impl Bar {
    /// Whether something holds this bar's centred group still. A dragged
    /// button holds it until it has flown home too, so home never moves
    /// under it.
    fn group_held(&self) -> bool {
        let hold = &self.group.hold;
        hold.pointer_over || hold.held_outside || hold.file_over || self.start_open || self.drag.lifted
    }

    /// When the waiting change lands, once nothing holds the group.
    fn settle_due(&self) -> Option<Instant> {
        self.group.hold.settle.map(|(first, last)| (last + SETTLE).min(first + CEILING))
    }

    /// Hold the list still or let the latest view land, as the bar's
    /// alignment, the pointer (`over_list` on a left-aligned bar) and `now`
    /// say. The media, tray and indicators waiting with it land too. Returns
    /// whether what shows changed.
    pub(in crate::ui::bar) fn follow_list_hold(&mut self, over_list: bool, now: Instant) -> bool {
        let held = if self.spec.is_centred() {
            self.group_held() || self.settle_due().is_some_and(|due| now < due)
        } else {
            over_list
        };
        if !held && self.window_list.frozen() && self.spec.is_centred() {
            self.keep_leaving_slots();
        }
        let landed = self.window_list.set_frozen(held);
        if !held {
            self.group.hold.settle = None;
        }
        landed | self.land_pending_media() | self.land_pending_tray() | self.land_pending_indicators()
    }

    /// Before a centred bar takes `view`: a view that adds or takes away a
    /// button from the last one taken holds the list until it settles; a view
    /// with the same buttons (a title, the active window, progress) leaves
    /// the settle's time alone.
    pub(in crate::ui::bar) fn settle_view(&mut self, view: &WindowListView, now: Instant) {
        if !self.spec.is_centred() {
            return;
        }
        let latest = &self.window_list.latest().slots;
        let same = view.slots.len() == latest.len()
            && view.slots.iter().all(|slot| latest.iter().any(|other| other.key == slot.key));
        if same {
            return;
        }
        let first = self.group.hold.settle.map_or(now, |(first, _)| first);
        self.group.hold.settle = Some((first, now));
        self.window_list.set_frozen(true);
    }

    /// After a centred bar took a view: one that brings back the buttons
    /// shown lets a waiting change go, unless something holds the group.
    pub(in crate::ui::bar) fn settled_back(&mut self, now: Instant) -> bool {
        let shown_again = self.window_list.pending_matches_shown();
        if !self.spec.is_centred() || self.group.hold.settle.is_none() || !shown_again || self.group_held() {
            return false;
        }
        self.group.hold.settle = None;
        self.follow_list_hold(false, now)
    }

    /// Whether a closed window's button still draws as it was: during the
    /// settle on a centred bar, until the pointer comes over the bar.
    pub(in crate::ui::bar) fn draws_gone_buttons(&self) -> bool {
        self.spec.is_centred() && !self.group.hold.pointer_over
    }

    /// The pointer came over the bar or left it.
    pub(in crate::ui::bar) fn set_pointer_over(&mut self, over: bool) {
        self.group.hold.pointer_over = over;
    }

    /// Whether a change waits to land, so a frame should follow to time it.
    fn settle_waits(&self) -> bool {
        self.spec.is_centred() && self.group.hold.settle.is_some()
    }

    /// Mark whether Start, opened from this bar's Start button, is on screen:
    /// while it is, it holds a centred group.
    pub fn set_start_open(&mut self, open: bool) -> bool {
        let changed = self.start_open != open;
        self.start_open = open;
        if changed {
            self.follow_group_hold(Instant::now());
        }
        changed
    }

    /// Hold this bar's group while a menu, the picker, a preview or a hive's
    /// card from it is open. Returns whether the bar should draw again: the
    /// change landed, or still waits and needs its time set.
    pub fn hold_group(&mut self, held: bool) -> bool {
        let changed = self.group.hold.held_outside != held;
        self.group.hold.held_outside = held;
        changed && self.follow_group_hold(Instant::now())
    }

    /// Hold this bar's group while a file dragged from another app is over
    /// the bar. Returns whether the bar should draw again.
    pub fn set_file_over(&mut self, over: bool) -> bool {
        let changed = self.group.hold.file_over != over;
        self.group.hold.file_over = over;
        changed && self.follow_group_hold(Instant::now())
    }

    /// Something that held a centred group may have let go: land the change
    /// when it is due. Returns whether the bar should draw again.
    pub(in crate::ui::bar) fn follow_group_hold(&mut self, now: Instant) -> bool {
        if !self.spec.is_centred() {
            return false;
        }
        self.follow_list_hold(false, now) || self.settle_waits()
    }

    /// How long until the waiting change lands, while nothing holds the
    /// group; the application draws the bar again then.
    pub fn settle_left(&self, now: Instant) -> Option<Duration> {
        if !self.settle_waits() || self.group_held() {
            return None;
        }
        self.settle_due().map(|due| due.saturating_duration_since(now))
    }

    /// The settle is over: the waiting change lands, unless something holds
    /// the group. Returns whether what shows changed.
    pub fn land_settled(&mut self, now: Instant) -> bool {
        self.spec.is_centred() && self.follow_list_hold(false, now)
    }
}
