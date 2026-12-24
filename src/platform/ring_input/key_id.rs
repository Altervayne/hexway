//! Which key of the keyboard an event is about. A layout switched to, or Num
//! Lock turned, while a key is held gives its repeats and its release another
//! virtual key, so a key is known by its scan code and its extended flag.

/// The virtual key of typed text no key made: its scan code is a character.
const VK_PACKET: u32 = 0xE7;

/// One key of the keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct KeyId(u32);

impl KeyId {
    const EXTENDED: u32 = 1 << 16;
    const BY_VIRTUAL_KEY: u32 = 1 << 17;
    /// The bits a key's packed word uses.
    pub(super) const MASK: u32 = (1 << 18) - 1;

    /// The key with `scan_code`; one a program sent without a scan code is
    /// known by its virtual key.
    pub(super) fn of(virtual_key: u32, scan_code: u32, extended: bool) -> KeyId {
        if scan_code == 0 || virtual_key == VK_PACKET {
            return KeyId(KeyId::BY_VIRTUAL_KEY | virtual_key & 0xFFFF);
        }
        KeyId(scan_code & 0xFFFF | if extended { KeyId::EXTENDED } else { 0 })
    }

    /// The key a `MAPVK_VK_TO_VSC_EX` answer names: an extended one's scan
    /// code follows an 0xE0 byte.
    pub(super) fn mapped(virtual_key: u32, answer: u32) -> KeyId {
        KeyId::of(virtual_key, answer & 0xFF, answer >> 8 == 0xE0)
    }

    pub(super) fn pack(self) -> u32 {
        self.0
    }

    pub(super) fn unpack(word: u32) -> KeyId {
        KeyId(word)
    }
}

/// How many keys are followed at once, more than ten fingers hold.
const MOST_KEYS: usize = 12;

/// A few keys, kept without allocating.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Keys([Option<KeyId>; MOST_KEYS]);

impl Keys {
    pub(super) fn contains(&self, key: KeyId) -> bool {
        self.0.contains(&Some(key))
    }

    /// Add `key`. Returns `false` with no room left for it.
    pub(super) fn add(&mut self, key: KeyId) -> bool {
        if self.contains(key) {
            return true;
        }
        let room = self.0.iter_mut().find(|place| place.is_none());
        room.map(|place| *place = Some(key)).is_some()
    }

    /// Take `key` out. Returns whether it was there.
    pub(super) fn remove(&mut self, key: KeyId) -> bool {
        let place = self.0.iter_mut().find(|place| **place == Some(key));
        place.map(|place| *place = None).is_some()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = KeyId> + '_ {
        self.0.iter().copied().flatten()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{KeyId, Keys, MOST_KEYS};

    #[test]
    fn a_key_is_its_scan_code_and_extended_flag_whatever_the_layout_calls_it() {
        assert_eq!(KeyId::of(0x51, 0x10, false), KeyId::of(0x41, 0x10, false), "Q on one layout, A on another");
        assert_ne!(KeyId::of(0x28, 0x50, true), KeyId::of(0x28, 0x50, false), "the arrow and the number pad's");
        assert_eq!(KeyId::mapped(0x28, 0xE050), KeyId::of(0x28, 0x50, true));
        assert_eq!(KeyId::mapped(0x78, 0x43), KeyId::of(0x78, 0x43, false));
    }

    #[test]
    fn a_key_with_no_scan_code_of_its_own_is_its_virtual_key() {
        assert_ne!(KeyId::of(0x51, 0, false), KeyId::of(0x41, 0, false));
        assert_ne!(KeyId::of(0x10, 0, false), KeyId::of(0x51, 0x10, false), "never taken for a scan code");
        assert_eq!(KeyId::of(0xE7, 0x65, false), KeyId::of(0xE7, 0x66, false), "typed text");
        assert_eq!(KeyId::mapped(0x51, 0), KeyId::of(0x51, 0, false), "no key of the layout makes it");
    }

    #[test]
    fn keys_are_held_once_each_up_to_the_room_there_is() {
        let key = |scan| KeyId::of(1, scan, false);
        let mut keys = Keys::default();
        assert!((1..=MOST_KEYS as u32).all(|scan| keys.add(key(scan))));
        assert!(keys.add(key(3)), "already there");
        assert!(!keys.add(key(99)));
        assert!(keys.remove(key(3)) && !keys.remove(key(3)) && !keys.contains(key(3)));
        assert!(keys.add(key(99)) && keys.contains(key(99)));
        assert!(!keys.is_empty() && Keys::default().is_empty());
    }
}
