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

/// FNV-1a over `text`: stable across runs.
pub(in crate::app) fn text_key(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}
