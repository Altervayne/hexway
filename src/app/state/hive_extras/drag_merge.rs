//! A window button dropped on another, or on a hive. The dragged button's
//! rest over its target is timed on the host; when it arms, the target wears
//! the drop ring and a tip beside it names what a release makes, never
//! taking the focus. A release then makes a new hive of both buttons'
//! windows, its naming popover open as for any new hive, or adds the dragged
//! windows the hive does not hold already to it, said on the chip with Undo. Leaving the target, a
//! release elsewhere or the drag ending takes the tip away. While a button
//! is dragged, plain Esc is borrowed as a hotkey and cancels the drag; it is
//! let go the moment no bar drags, however the drag ended: a release, a lost
//! capture, its window closing, or its bar rebuilt.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_words::{SUGGESTED_NAME, hive_phrase};
use super::super::timers::{DRAG_MERGE, DRAG_MERGE_TIMER};
use crate::config::CapturedWindow;
use crate::locale::{PluralKey, TemplateKey, TextKey};
use crate::platform::{EscapeHotkey, WindowHandle, snapshot_windows};
use crate::ui::copy::Phrase;
use crate::ui::{MergeDrop, MergeTarget, WindowFlyout};

const NEW_HIVE: TextKey = TextKey::new("hive.drag.new_hive");
const ADD_ONE: TemplateKey<2> = TemplateKey::new("hive.drag.add_one", ["app", "hive"]);
const ADD_MANY: PluralKey<2> = PluralKey::new("hive.drag.add_many", ["app", "hive"]);

/// A dragged button resting over a target: on which bar, and whether its
/// tip shows.
#[derive(Default)]
pub(in crate::app::state) struct DragMerge {
    resting: Option<WindowHandle>,
    tip: bool,
    /// Esc, held while a button is dragged.
    escape: Option<EscapeHotkey>,
}

/// What the drag's state asks of Esc and the tip.
#[derive(Debug, PartialEq, Eq)]
struct DragFollow {
    /// Hold Esc (`true`) or let it go (`false`); `None` leaves it.
    escape: Option<bool>,
    end_tip: bool,
}

/// The dragged `windows` a hive does not hold already: only these join it.
fn not_held(windows: &[isize], held: &[isize]) -> Vec<isize> {
    windows.iter().copied().filter(|bits| !held.contains(bits)).collect()
}

/// Esc held exactly while a button is `dragging`, `held` saying whether it
/// is now; a tip or rest (`aiming`) outlives no drag.
fn drag_follow(dragging: bool, held: bool, aiming: bool) -> DragFollow {
    DragFollow {
        escape: (dragging != held).then_some(dragging),
        end_tip: !dragging && aiming,
    }
}

impl AppState {
    /// A dragged button began resting over another or a hive on `bar`: its
    /// rest is timed, and a tip for the target it left goes.
    pub(in crate::app::state) fn on_merge_rest(&mut self, bar: WindowHandle) {
        self.end_merge_tip();
        self.hives.merge.resting = Some(bar);
        let _ = self.host.handle().start_interval_timer(DRAG_MERGE_TIMER, DRAG_MERGE);
    }

    /// The rest was long enough: the target arms, and its tip shows.
    pub(in crate::app::state) fn on_drag_merge_timer(&mut self) {
        self.host.handle().stop_timer(DRAG_MERGE_TIMER);
        let Some(bar) = self.hives.merge.resting.take() else {
            return;
        };
        let Some(instance) = self.bars.iter_mut().find(|instance| instance.handle == bar) else {
            return;
        };
        if !instance.bar.arm_merge() {
            return;
        }
        instance.handle.invalidate_all();
        let (Some((target, _)), Some(dragged)) = (instance.bar.merge_aim(), instance.bar.dragged_slot()) else {
            return;
        };
        let (key, words) = match target {
            MergeTarget::Button(key) => (key, self.catalog().text(NEW_HIVE).to_owned()),
            MergeTarget::Hive(key) => (key, self.add_words(bar, dragged, key)),
        };
        let style = self.settings.effective.look.start_style;
        let tip = WindowFlyout::tip(&words, style, self.catalog());
        self.show_passive_flyout(bar, key, tip, false);
        self.hives.merge.tip = self.flyout.visible;
    }

    /// "Add Chat to Writing", or with a count for a group's windows.
    fn add_words(&self, bar: WindowHandle, dragged: u64, hive: u64) -> String {
        let count = self.slot_on(bar, dragged).map_or(0, |slot| slot.windows.len());
        let app = self.slot_on(bar, dragged).map(|slot| self.slot_app_name(&slot)).unwrap_or_default();
        let named = self.hive_of_key(hive).and_then(|hive| hive.name);
        let phrase = match count {
            0 | 1 => Phrase::new(ADD_ONE),
            count => Phrase::counted(ADD_MANY, count),
        };
        phrase
            .with("app", app)
            .with_phrase("hive", hive_phrase(named.as_deref()))
            .render(self.catalog())
    }

    /// The tip goes, and nothing waits to arm.
    pub(in crate::app::state) fn end_merge_tip(&mut self) {
        self.hives.merge.resting = None;
        self.host.handle().stop_timer(DRAG_MERGE_TIMER);
        if std::mem::take(&mut self.hives.merge.tip) {
            self.close_flyout(false);
        }
    }

    /// Hold Esc while any bar's button is dragged, and let it go, with any
    /// tip or rest, the moment none is.
    pub(in crate::app::state) fn hold_escape_while_dragging(&mut self) {
        let dragging = self.bars.iter().any(|instance| instance.bar.is_dragging());
        let merge = &self.hives.merge;
        let follow = drag_follow(dragging, merge.escape.is_some(), merge.tip || merge.resting.is_some());
        match follow.escape {
            Some(true) => self.hives.merge.escape = EscapeHotkey::register(self.host.handle()).ok(),
            Some(false) => self.hives.merge.escape = None,
            None => {}
        }
        if follow.end_tip {
            self.end_merge_tip();
        }
    }

    /// Esc during a button drag: every button flies home and the tip goes.
    /// Returns whether a drag was under way.
    pub(in crate::app::state) fn cancel_button_drag(&mut self) -> bool {
        if self.hives.merge.escape.take().is_none() {
            return false;
        }
        self.end_merge_tip();
        let mut flying = false;
        for instance in &mut self.bars {
            if instance.bar.cancel_drag() {
                instance.handle.invalidate_all();
                flying = true;
            }
        }
        if flying {
            let flight = super::super::timers::DRAG_FLIGHT;
            let _ = self.host.handle().start_interval_timer(super::super::timers::DRAG_FLIGHT_TIMER, flight);
        }
        true
    }

    /// Whether the merge tip shows, which hovering the bar leaves alone.
    pub(in crate::app::state) fn merge_tip_shown(&self) -> bool {
        self.hives.merge.tip
    }

    /// A release on an armed target on `bar`: the hive it makes or grows.
    pub(in crate::app::state) fn on_merge_drop(&mut self, bar: WindowHandle, drop: MergeDrop) {
        self.end_merge_tip();
        match drop {
            MergeDrop::NewHive { dragged, with } => {
                let windows: Vec<isize> = [with, dragged]
                    .into_iter()
                    .filter_map(|key| self.slot_on(bar, key))
                    .flat_map(|slot| slot.windows)
                    .collect();
                let screens = self.hive_screens();
                let snapshots = snapshot_windows();
                let captured: Vec<(isize, CapturedWindow)> = windows
                    .iter()
                    .filter_map(|bits| self.windows.model.entry(*bits).cloned())
                    .filter_map(|entry| Some((entry.bits(), self.captured_window(&entry, &screens, &snapshots)?)))
                    .collect();
                if captured.len() < 2 {
                    return;
                }
                let name = self.catalog().text(SUGGESTED_NAME).to_owned();
                self.make_hive(bar, captured, 0, (name, None));
            }
            MergeDrop::AddToHive { dragged, hive } => {
                let (Some(hive), Some(slot)) = (self.hive_of_key(hive), self.slot_on(bar, dragged)) else {
                    return;
                };
                let held: Vec<isize> = {
                    let candidates = self.hive_candidates();
                    let bound = self.hive_bound(&hive, &candidates);
                    bound.iter().filter_map(|(_, at)| at.map(|at| candidates[at].window.bits())).collect()
                };
                let windows = not_held(&slot.windows, &held);
                if !windows.is_empty() {
                    self.add_windows_to_hive(&hive, &windows);
                }
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DragFollow, drag_follow, not_held};

    #[test]
    fn a_hive_takes_only_the_dragged_windows_it_does_not_hold() {
        assert_eq!(not_held(&[1, 2, 3], &[2, 9]), [1, 3]);
        assert_eq!(not_held(&[2], &[2]), [], "a window it holds is not added twice");
        assert_eq!(not_held(&[4, 5], &[]), [4, 5]);
    }

    #[test]
    fn esc_is_held_only_while_a_button_is_dragged_and_no_tip_outlives_the_drag() {
        let follow = |escape, end_tip| DragFollow { escape, end_tip };
        assert_eq!(drag_follow(true, false, false), follow(Some(true), false));
        assert_eq!(drag_follow(true, true, true), follow(None, false));
        assert_eq!(drag_follow(false, true, true), follow(Some(false), true));
        assert_eq!(drag_follow(false, true, false), follow(Some(false), false));
        assert_eq!(drag_follow(false, false, true), follow(None, true));
        assert_eq!(drag_follow(false, false, false), follow(None, false));
    }
}
