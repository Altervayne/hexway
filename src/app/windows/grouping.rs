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
    use super::{ListSlot, in_dragged_order, pins_in_order};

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
