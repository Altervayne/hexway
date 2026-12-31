//! What the keyboard hook works for, packed in one word it reads per event:
//! which ring is open, which shortcut closes it, and how long a held key may take to
//! repeat.

// -- Crate Imports --
use super::key_id::KeyId;
use super::opening_keys::OpeningKeys;

/// The ring's shortcut: its main key, and which of Ctrl, Alt
/// and Shift it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Shortcut {
    /// Never 0.
    pub(super) key: u8,
    /// The key itself, on the layout the shortcut was pressed on.
    pub(super) id: KeyId,
    pub(super) control: bool,
    pub(super) alt: bool,
    pub(super) shift: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct RingOrder {
    /// Counts the rings opened, so a new one starts afresh.
    pub(super) ring: u8,
    /// A ring is open. Closed, the hook only sees a held key through.
    pub(super) open: bool,
    /// The shortcut as it is set: pressed again, it is left to its hotkey,
    /// which closes the ring.
    pub(super) shortcut: Option<Shortcut>,
    /// The shortcut opened the ring, so its release is said. Not so for a ring
    /// the side button opened.
    pub(super) by_shortcut: bool,
    /// The modifiers of the click that opened the ring.
    pub(super) opening: OpeningKeys,
    /// The longest a held key waits before it repeats, in milliseconds: a
    /// press of it later than this is a fresh one.
    pub(super) repeat_gap: u16,
}

impl RingOrder {
    pub(super) fn pack(self) -> u64 {
        let shortcut = self.shortcut.map_or(0, |shortcut| {
            u64::from(shortcut.key)
                | u64::from(shortcut.control) << 8
                | u64::from(shortcut.alt) << 9
                | u64::from(shortcut.shift) << 10
                | u64::from(shortcut.id.pack()) << 12
        });
        shortcut | u64::from(self.open) << 11 | u64::from(self.by_shortcut) << 30 | u64::from(self.ring) << 32 | self.opening.pack() << 40 | u64::from(self.repeat_gap) << 48
    }

    pub(super) fn unpack(word: u64) -> RingOrder {
        let bit = |place: u32| word >> place & 1 == 1;
        let key = word as u8;
        RingOrder {
            ring: (word >> 32) as u8,
            open: bit(11),
            shortcut: (key != 0).then(|| Shortcut {
                key,
                id: KeyId::unpack((word >> 12) as u32 & KeyId::MASK),
                control: bit(8),
                alt: bit(9),
                shift: bit(10),
            }),
            by_shortcut: bit(30),
            opening: OpeningKeys::unpack(word >> 40),
            repeat_gap: (word >> 48) as u16,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OpeningKeys, RingOrder, Shortcut};
    use crate::platform::ring_input::key_id::KeyId;

    #[test]
    fn an_order_survives_its_word() {
        let either = [false, true];
        for (control, alt, shift) in either.into_iter().flat_map(|c| either.into_iter().flat_map(move |a| either.map(|s| (c, a, s)))) {
            for (ring, id) in [(0, KeyId::of(0x87, 0, false)), (1, KeyId::of(0x87, 0x76, false)), (u8::MAX, KeyId::of(0x28, 0x50, true))] {
                let shortcut = Some(Shortcut { key: 0x87, id, control, alt, shift });
                let opening = OpeningKeys::unpack(u64::from(ring) % 8);
                let repeat_gap = 1200 + u16::from(ring) / 2;
                let order = RingOrder { ring, open: control, shortcut, by_shortcut: shift, opening, repeat_gap };
                assert_eq!(RingOrder::unpack(order.pack()), order);
                let bare = RingOrder { shortcut: None, ..order };
                assert_eq!(RingOrder::unpack(bare.pack()), bare);
            }
        }
        assert_eq!(RingOrder::unpack(0), RingOrder::default(), "at first no ring is open");
    }
}
