//! The list as shown, and the rule that keeps it still under the pointer.
//! While the pointer is over the list, a new view updates the buttons that
//! stay in place, a slot that went away leaves an inert placeholder, and new
//! slots wait; when the pointer leaves, the latest view lands whole. So a
//! click never lands on a neighbour that slid under it.

// -- Crate Imports --
use super::{WindowListView, WindowSlot};

/// The list a bar shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui::bar) struct WindowListState {
    shown: WindowListView,
    /// Slots that went away while frozen, shown as placeholders.
    placeholders: Vec<u64>,
    /// The latest view while frozen.
    pending: Option<WindowListView>,
    frozen: bool,
    /// The buttons draw their titles, as the bar last laid them out.
    titles_drawn: bool,
}

impl WindowListState {
    /// Whether the list holds still under the pointer.
    pub(in crate::ui::bar) fn frozen(&self) -> bool {
        self.frozen
    }

    pub(in crate::ui::bar) fn shown(&self) -> &WindowListView {
        &self.shown
    }

    pub(in crate::ui::bar) fn slot(&self, key: u64) -> Option<&WindowSlot> {
        self.shown.slots.iter().find(|slot| slot.key == key)
    }

    /// The child row with `key`, and the slot it belongs to.
    pub(in crate::ui::bar) fn child(&self, key: u64) -> Option<(&WindowSlot, &super::WindowChild)> {
        self.shown.slots.iter().find_map(|slot| {
            slot.children
                .iter()
                .find(|child| child.key == key)
                .map(|child| (slot, child))
        })
    }

    pub(in crate::ui::bar) fn is_placeholder(&self, key: u64) -> bool {
        self.placeholders.contains(&key)
    }

    /// Take a new view. `titles_drawn` says whether the buttons draw their
    /// titles as the bar lays them out now. Returns whether what the bar draws
    /// changed: on buttons without titles a title alone changes nothing.
    pub(in crate::ui::bar) fn offer(&mut self, view: WindowListView, titles_drawn: bool) -> bool {
        self.titles_drawn = titles_drawn;
        let same = |first: &WindowSlot, second: &WindowSlot| {
            if titles_drawn {
                first == second
            } else {
                WindowSlot {
                    label: String::new(),
                    ..first.clone()
                } == WindowSlot {
                    label: String::new(),
                    ..second.clone()
                }
            }
        };
        if !self.frozen {
            let changed = view.buttons != self.shown.buttons
                || view.slots.len() != self.shown.slots.len()
                || view
                    .slots
                    .iter()
                    .zip(&self.shown.slots)
                    .any(|(fresh, shown)| !same(fresh, shown))
                || !self.placeholders.is_empty();
            self.shown = view;
            self.placeholders.clear();
            return changed;
        }
        let mut changed = false;
        for slot in &mut self.shown.slots {
            match view.slots.iter().find(|fresh| fresh.key == slot.key) {
                Some(fresh) => {
                    // A slot that came back while frozen answers clicks again.
                    if let Some(index) = self.placeholders.iter().position(|key| *key == slot.key) {
                        self.placeholders.remove(index);
                        changed = true;
                    }
                    if !same(fresh, slot) {
                        changed = true;
                    }
                    *slot = fresh.clone();
                }
                None if !self.placeholders.contains(&slot.key) => {
                    self.placeholders.push(slot.key);
                    changed = true;
                }
                None => {}
            }
        }
        self.pending = Some(view);
        changed
    }

    /// The last view taken: the one waiting to land, else the one shown.
    pub(in crate::ui::bar) fn latest(&self) -> &WindowListView {
        self.pending.as_ref().unwrap_or(&self.shown)
    }

    /// Whether the view waiting to land shows the same buttons as the list
    /// does now, in any order; true when none waits.
    pub(in crate::ui::bar) fn pending_matches_shown(&self) -> bool {
        self.pending.as_ref().is_none_or(|view| {
            view.slots.len() == self.shown.slots.len()
                && view.slots.iter().all(|slot| self.shown.slots.iter().any(|shown| shown.key == slot.key))
        })
    }

    /// The pointer entered or left the list. Leaving lands the latest view;
    /// returns whether what shows changed.
    pub(in crate::ui::bar) fn set_frozen(&mut self, frozen: bool) -> bool {
        if self.frozen == frozen {
            return false;
        }
        self.frozen = frozen;
        if frozen {
            return false;
        }
        match self.pending.take() {
            Some(view) => self.offer(view, self.titles_drawn),
            None => {
                let had = !self.placeholders.is_empty();
                self.placeholders.clear();
                had
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::WindowListState;
    use crate::config::WindowButtons;
    use crate::ui::bar::window_list::{WindowListView, WindowSlot};

    fn slot(key: u64, label: &str) -> WindowSlot {
        WindowSlot {
            key,
            icon: None,
            initial: 'A',
            label: label.to_owned(),
            windows: 1,
            active: false,
            attention: false,
            watched: false,
            hung: false,
            starting: false,
            children: Vec::new(),
            hive: None,
            hive_tab: None,
            own: false,
            face: None,
            badge: Default::default(),
        }
    }

    fn view(slots: Vec<WindowSlot>) -> WindowListView {
        WindowListView {
            slots,
            buttons: None,
        }
    }

    #[test]
    fn under_the_pointer_a_gone_slot_leaves_a_placeholder_and_a_new_one_waits() {
        let mut state = WindowListState::default();
        state.offer(view(vec![slot(1, "a"), slot(2, "b")]), true);
        state.set_frozen(true);
        assert!(state.offer(view(vec![slot(2, "b2"), slot(3, "c")]), true));
        let keys: Vec<u64> = state.shown().slots.iter().map(|slot| slot.key).collect();
        assert_eq!(keys, [1, 2]);
        assert!(state.is_placeholder(1));
        assert_eq!(state.slot(2).map(|slot| slot.label.as_str()), Some("b2"));
        assert!(state.set_frozen(false));
        let keys: Vec<u64> = state.shown().slots.iter().map(|slot| slot.key).collect();
        assert_eq!(keys, [2, 3]);
        assert!(!state.is_placeholder(1));
    }

    #[test]
    fn away_from_the_pointer_a_view_lands_at_once_and_an_equal_one_changes_nothing() {
        let mut state = WindowListState::default();
        assert!(state.offer(view(vec![slot(1, "a")]), true));
        assert!(!state.offer(view(vec![slot(1, "a")]), true));
    }

    #[test]
    fn a_title_change_repaints_only_buttons_that_draw_titles() {
        let mut state = WindowListState::default();
        let icons = |label: &str| WindowListView {
            slots: vec![slot(1, label)],
            buttons: Some(WindowButtons::Icons),
        };
        state.offer(icons("build 1%"), false);
        assert!(!state.offer(icons("build 2%"), false), "no title is drawn");
        let labels = |label: &str| WindowListView {
            slots: vec![slot(1, label)],
            buttons: Some(WindowButtons::Labels),
        };
        state.offer(labels("build 2%"), true);
        assert!(state.offer(labels("build 3%"), true));
    }

    #[test]
    fn a_slot_that_comes_back_while_frozen_is_live_again() {
        let mut state = WindowListState::default();
        state.offer(view(vec![slot(1, "a"), slot(2, "b")]), true);
        state.set_frozen(true);
        state.offer(view(vec![slot(2, "b")]), true);
        assert!(state.is_placeholder(1));
        state.offer(view(vec![slot(1, "a"), slot(2, "b")]), true);
        assert!(
            !state.is_placeholder(1),
            "its window is back; the click should work"
        );
    }
}
