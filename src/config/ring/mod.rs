//! The quick ring as the files hold it: the `[quick_ring]` keys, the item
//! records of `settings.ini`, their trust, the edits of them and the suggested
//! set.

// Submodules.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing edits a ring yet"))]
mod edits;
mod keys;
mod records;
#[cfg_attr(not(test), expect(dead_code, reason = "nothing offers the set yet"))]
mod suggested;
mod target;
mod trust;

pub use edits::{RingEdit, RingRefusal, ring_edit};
pub use keys::{EffectiveRing, RingSize, SideButton};
pub(in crate::config) use keys::{
    KEY_RING_HOTKEY, KEY_RING_SHAPE, KEY_RING_SIZE, KEY_SIDE_BUTTON, RingLayer, SECTION_QUICK_RING, read_ring_section, shape_token,
};
pub(in crate::config) use records::read_ring;
pub use records::{INNER_SLOTS, RING_SLOTS, RingContent, RingItem, RingPick, RingRecords, ring_record};
pub use suggested::suggested_set;
pub use target::RingTarget;
pub use trust::untrusted_ring_pick;
