//! A bar's window list as slots: pinned apps first in their saved order, each
//! holding its open windows, then running apps in the order their first
//! window was first seen, each holding its windows in the same order, so a
//! title change never moves a button. With grouping by window, every window is
//! its own slot. A slot's key is stable for as long as it lives: the app's or
//! the pin's for a group, the window's handle and generation for one window.

// -- Crate Imports --
use super::identity::app_key;
use super::model::{WindowEntry, WindowModel};
use crate::config::WindowGrouping;

/// One button's worth of windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct ListSlot {
    pub(in crate::app) key: u64,
    /// The pin the slot stands for, by its index among the pins.
    pub(in crate::app) pin: Option<usize>,
    /// The windows' handle bits, oldest first.
    pub(in crate::app) windows: Vec<isize>,
}

/// What decides one bar's slots.
pub(in crate::app) struct ListRules<'rules> {
    pub(in crate::app) grouping: WindowGrouping,
    /// Each pin shown on this bar, by id, in order.
    pub(in crate::app) pins: &'rules [String],
    /// Whether a window's button belongs on this bar.
    pub(in crate::app) on_this_bar: &'rules dyn Fn(&WindowEntry) -> bool,
    /// The pin a window belongs to, by its index among `pins`.
    pub(in crate::app) pin_of: &'rules dyn Fn(&WindowEntry) -> Option<usize>,
}

/// The slots a bar shows, in order.
pub(in crate::app) fn list_slots(model: &WindowModel, rules: &ListRules<'_>) -> Vec<ListSlot> {
    let mut shown: Vec<&WindowEntry> = model
        .entries()
        .iter()
        .filter(|entry| entry.is_listed() && !entry.held && (rules.on_this_bar)(entry))
        .collect();
    shown.sort_by_key(|entry| entry.serial);
    let pin_of = |entry: &WindowEntry| (rules.pin_of)(entry).filter(|pin| *pin < rules.pins.len());
    let mut slots: Vec<ListSlot> = Vec::new();
    for (pin, id) in rules.pins.iter().enumerate() {
        let windows: Vec<isize> = shown
            .iter()
            .filter(|entry| pin_of(entry) == Some(pin))
            .map(|entry| entry.bits())
            .collect();
        match rules.grouping {
            WindowGrouping::Window if !windows.is_empty() => {
                slots.extend(
                    windows
                        .iter()
                        .map(|bits| window_slot(model, *bits, Some(pin))),
                );
            }
            _ => slots.push(ListSlot {
                key: text_key(&format!("pin:{id}")),
                pin: Some(pin),
                windows,
            }),
        }
    }
    for entry in shown.iter().filter(|entry| pin_of(entry).is_none()) {
        match rules.grouping {
            WindowGrouping::Window => slots.push(window_slot(model, entry.bits(), None)),
            WindowGrouping::App => {
                let key = text_key(&app_key(entry));
                match slots
                    .iter_mut()
                    .find(|slot| slot.key == key && slot.pin.is_none())
                {
                    Some(slot) => slot.windows.push(entry.bits()),
                    None => slots.push(ListSlot {
                        key,
                        pin: None,
                        windows: vec![entry.bits()],
                    }),
                }
            }
        }
    }
    slots
}

fn window_slot(model: &WindowModel, bits: isize, pin: Option<usize>) -> ListSlot {
    let generation = model.entry(bits).map_or(0, |entry| entry.generation);
    ListSlot {
        key: text_key(&format!("window:{bits}:{generation}")),
        pin,
        windows: vec![bits],
    }
}

/// Put `slots` in the order a drag left them: a slot `order` names takes its
/// place there; one it does not name (a window opened since) follows, in the
/// order it had. The pinned slots fill the places pins hold in that order in
/// the saved pin order, so the saved order always wins among pins, an undo
/// of a pin reorder included.
pub(in crate::app) fn in_dragged_order(slots: &mut [ListSlot], order: &[u64]) {
    if order.is_empty() {
        return;
    }
    let pinned: Vec<ListSlot> = slots
        .iter()
        .filter(|slot| slot.pin.is_some())
        .cloned()
        .collect();
    let rank = |slot: &ListSlot| {
        order
            .iter()
            .position(|key| *key == slot.key)
            .unwrap_or(order.len())
    };
    slots.sort_by_key(rank);
    let mut saved = pinned.into_iter();
    for slot in slots.iter_mut().filter(|slot| slot.pin.is_some()) {
        if let Some(next) = saved.next() {
            *slot = next;
        }
    }
}

/// The pins, by their index, in the order they first appear in `order`, each
/// once: an app pinned with several windows has a slot per window.
pub(in crate::app) fn pins_in_order(order: &[u64], slots: &[ListSlot]) -> Vec<usize> {
    let mut pins: Vec<usize> = Vec::new();
    for key in order {
        let pin = slots
            .iter()
            .find(|slot| slot.key == *key)
            .and_then(|slot| slot.pin);
        if let Some(pin) = pin.filter(|pin| !pins.contains(pin)) {
            pins.push(pin);
        }
    }
    pins
}

/// Where in the pin order a pin made from the slot `key` goes so that the
/// bar's slots keep their order: after every pin shown before it. `None` when
/// the bar shows no pins, so the new pin shows on another bar and goes last.
pub(in crate::app) fn pin_insert_index(slots: &[ListSlot], key: u64) -> Option<usize> {
    if !slots.iter().any(|slot| slot.pin.is_some()) {
        return None;
    }
    let at = slots.iter().position(|slot| slot.key == key)?;
    let mut before: Vec<usize> = slots[..at].iter().filter_map(|slot| slot.pin).collect();
    before.sort_unstable();
    before.dedup();
    Some(before.len())
}

/// The order a bar keeps after a slot's key changed from `old` to `new` (a
/// pin made or taken away): its dragged order, or the slots as shown when it
/// has none, with `new` just before `old`. Both stay, so an undo that brings
/// `old` back finds it in the same place.
pub(in crate::app) fn kept_in_place(order: &[u64], shown: &[u64], old: u64, new: u64) -> Vec<u64> {
    let mut kept = if order.is_empty() { shown.to_vec() } else { order.to_vec() };
    if old == new {
        return kept;
    }
    kept.retain(|key| *key != new);
    match kept.iter().position(|key| *key == old) {
        Some(at) => kept.insert(at, new),
        None => kept.push(new),
    }
    kept
}

/// The order a bar keeps after an edit gave the button of `old`'s windows a
/// new key among the slots it shows `now`; `shown` is what it showed before.
/// `None` when the key stayed or the button went.
pub(in crate::app) fn order_after_edit(
    order: &[u64],
    shown: &[ListSlot],
    old: &ListSlot,
    now: &[ListSlot],
) -> Option<Vec<u64>> {
    let first = old.windows.first()?;
    let new = now.iter().find(|slot| slot.windows.contains(first))?.key;
    if new == old.key {
        return None;
    }
    let keys: Vec<u64> = shown.iter().map(|slot| slot.key).collect();
    Some(kept_in_place(order, &keys, old.key, new))
}

/// FNV-1a over `text`: stable across runs.
pub(in crate::app) fn text_key(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ListSlot, in_dragged_order, kept_in_place, order_after_edit, pin_insert_index, pins_in_order};

    fn slot(key: u64) -> ListSlot {
        ListSlot {
            key,
            pin: None,
            windows: Vec::new(),
        }
    }

    fn pinned(key: u64, pin: usize) -> ListSlot {
        ListSlot {
            pin: Some(pin),
            ..slot(key)
        }
    }

    #[test]
    fn a_pinned_app_with_several_window_slots_counts_once_in_the_pin_order() {
        // Grouped by window: pin 0 has two windows, pin 1 one.
        let slots = vec![pinned(10, 0), pinned(11, 0), pinned(20, 1)];
        assert_eq!(pins_in_order(&[20, 10, 11], &slots), [1, 0]);
        assert_eq!(pins_in_order(&[11, 10, 20], &slots), [0, 1]);
        assert_eq!(pins_in_order(&[10, 20, 11], &slots), [0, 1]);
    }

    #[test]
    fn the_saved_pin_order_wins_among_pins_over_a_dragged_order() {
        // A drag put pin 1 first; an undo brought the saved order back.
        let mut slots = vec![pinned(10, 0), pinned(20, 1), slot(3)];
        in_dragged_order(&mut slots, &[20, 3, 10]);
        let keys: Vec<u64> = slots.iter().map(|slot| slot.key).collect();
        assert_eq!(keys, [10, 3, 20], "the running app keeps its dragged place");
    }

    fn keys(slots: &[ListSlot]) -> Vec<u64> {
        slots.iter().map(|slot| slot.key).collect()
    }

    #[test]
    fn pinning_a_running_slot_keeps_every_button_where_it_was() {
        // Pin 0 (key 10), then running 1, 2 and 3; slot 2 is pinned, and as
        // a pin its key becomes 20.
        let shown = vec![pinned(10, 0), slot(1), slot(2), slot(3)];
        let at = pin_insert_index(&shown, 2).expect("the bar shows pins");
        assert_eq!(at, 1, "after the one pin shown before it");
        let order = kept_in_place(&[], &keys(&shown), 2, 20);
        // As the bar makes them: pins first in the new saved order.
        let mut after = vec![pinned(10, 0), pinned(20, 1), slot(1), slot(3)];
        in_dragged_order(&mut after, &order);
        assert_eq!(keys(&after), [10, 1, 20, 3]);
        // An undo brings the running key back: it keeps the place too.
        let mut undone = vec![pinned(10, 0), slot(1), slot(3), slot(2)];
        in_dragged_order(&mut undone, &order);
        assert_eq!(keys(&undone), [10, 1, 2, 3]);
    }

    #[test]
    fn a_pin_made_between_pins_takes_the_place_between_them() {
        let shown = vec![pinned(10, 0), slot(2), pinned(11, 1)];
        assert_eq!(pin_insert_index(&shown, 2), Some(1));
        let order = kept_in_place(&keys(&shown), &[], 2, 20);
        let mut after = vec![pinned(10, 0), pinned(20, 1), pinned(11, 2)];
        in_dragged_order(&mut after, &order);
        assert_eq!(keys(&after), [10, 20, 11]);
        let windows = vec![pinned(10, 0), pinned(12, 0), slot(2)];
        assert_eq!(pin_insert_index(&windows, 2), Some(1), "a pin with two window slots counts once");
        assert_eq!(pin_insert_index(&[slot(1), slot(2)], 2), None, "a bar without pins");
    }

    #[test]
    fn unpinning_a_running_pin_keeps_its_button_where_it_was() {
        let shown = vec![pinned(10, 0), slot(1), pinned(11, 1), slot(3)];
        // Unpinned, pin 1's windows group as the running key 30.
        let order = kept_in_place(&[], &keys(&shown), 11, 30);
        let mut after = vec![pinned(10, 0), slot(1), slot(3), slot(30)];
        in_dragged_order(&mut after, &order);
        assert_eq!(keys(&after), [10, 1, 30, 3]);
        assert_eq!(kept_in_place(&[5, 6], &[], 6, 6), [5, 6], "a key that stays changes nothing");
    }

    #[test]
    fn an_edit_that_gives_a_button_a_new_key_keeps_it_in_place_and_one_that_does_not_changes_nothing() {
        let window = |key: u64, bits: isize| ListSlot { windows: vec![bits], ..slot(key) };
        let shown = vec![pinned(10, 0), window(1, 71), window(2, 72), window(3, 73)];
        let pinned_now = ListSlot { windows: vec![72], ..pinned(20, 1) };
        let now = vec![pinned(10, 0), pinned_now, window(1, 71), window(3, 73)];
        assert_eq!(order_after_edit(&[], &shown, &shown[2], &now), Some(vec![10, 1, 20, 2, 3]));
        assert_eq!(order_after_edit(&[], &shown, &shown[1], &now), None, "its key stayed");
        assert_eq!(order_after_edit(&[], &shown, &shown[0], &now), None, "a pin with no window");
    }

    #[test]
    fn a_dragged_order_holds_and_a_new_slot_follows_it() {
        let mut slots = vec![slot(1), slot(2), slot(3), slot(4)];
        in_dragged_order(&mut slots, &[3, 1, 2]);
        let keys: Vec<u64> = slots.iter().map(|slot| slot.key).collect();
        assert_eq!(keys, [3, 1, 2, 4]);
        let mut untouched = vec![slot(2), slot(1)];
        in_dragged_order(&mut untouched, &[]);
        assert_eq!(untouched[0].key, 2);
    }
}
