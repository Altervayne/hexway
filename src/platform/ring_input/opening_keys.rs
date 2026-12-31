//! The modifiers of the click that opened the ring, while they stay held from
//! that press. A person still holding them steers the ring, so they make no
//! chord of its keys, and the app must not read their release as a modifier
//! pressed alone, however many times they repeated meanwhile. One let go and
//! pressed anew is an ordinary modifier.

// -- Crate Imports --
use super::button_rules::Keys;
use super::rules::{VK_CONTROL, VK_MENU, VK_SHIFT};
use crate::platform::masking_key::acts_alone;

/// The modifier `key` is, either side, as the key that stands for both.
fn family(key: u32) -> Option<u32> {
    match key {
        VK_SHIFT | 0xA0 | 0xA1 => Some(VK_SHIFT),
        VK_CONTROL | 0xA2 | 0xA3 => Some(VK_CONTROL),
        VK_MENU | 0xA4 | 0xA5 => Some(VK_MENU),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct OpeningKeys {
    control: bool,
    alt: bool,
    shift: bool,
}

impl OpeningKeys {
    pub(super) fn of(keys: Keys) -> OpeningKeys {
        OpeningKeys { control: keys.control, alt: keys.alt, shift: keys.shift }
    }

    /// Three bits, for the ring's order.
    pub(super) fn pack(self) -> u64 {
        u64::from(self.control) | u64::from(self.alt) << 1 | u64::from(self.shift) << 2
    }

    pub(super) fn unpack(bits: u64) -> OpeningKeys {
        OpeningKeys { control: bits & 1 != 0, alt: bits & 2 != 0, shift: bits & 4 != 0 }
    }

    /// Whether `key` is one of these, still held from the click.
    pub(super) fn takes(self, key: u32) -> bool {
        match family(key) {
            Some(VK_CONTROL) => self.control,
            Some(VK_MENU) => self.alt,
            Some(VK_SHIFT) => self.shift,
            _ => false,
        }
    }

    /// Whether one is still held, so the hook has to stay.
    pub(super) fn holds(self) -> bool {
        self != OpeningKeys::default()
    }

    /// Drop those Windows no longer shows down: their release went by unheard.
    pub(super) fn prune(&mut self, mut is_down: impl FnMut(u32) -> bool) {
        for key in [VK_CONTROL, VK_MENU, VK_SHIFT] {
            if self.takes(key) && !is_down(key) {
                self.drop_key(key);
            }
        }
    }

    /// Follow one key event. Returns whether it is a repeat of a held one that
    /// has to be masked, as the mask sent before it no longer covers it.
    pub(super) fn follow(&mut self, key: u32, down: bool, mut is_down: impl FnMut(u32) -> bool) -> bool {
        if !self.takes(key) {
            return false;
        }
        let Some(family) = family(key) else {
            return false;
        };
        if down {
            // Up before this press: it was let go unheard, and this is anew.
            if !is_down(family) {
                self.drop_key(family);
                return false;
            }
            return acts_alone(self.control, self.alt, self.shift);
        }
        // The two sides of a modifier differ in their last bit.
        if key < 0xA0 || !is_down(key ^ 1) {
            self.drop_key(family);
        }
        false
    }

    fn drop_key(&mut self, family: u32) {
        match family {
            VK_CONTROL => self.control = false,
            VK_MENU => self.alt = false,
            _ => self.shift = false,
        }
    }
}
