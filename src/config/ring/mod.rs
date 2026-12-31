//! The quick ring as the files hold it: the `[quick_ring]` keys, the item
//! records of `settings.ini`, their trust, the edits of them and the suggested
//! set.

// Submodules.
mod edits;
mod keys;
mod mouse_click;
mod records;
mod slots;
mod suggested;
mod target;
mod trust;

pub use edits::{RingEdit, RingRefusal, RingSpot, ring_edit};
pub use keys::{EffectiveRing, RingEditor, RingSize, SideButton};
pub use mouse_click::{ChordButton, ChordKey, MouseChord, MouseClick};
pub(in crate::config) use keys::{
    KEY_MOUSE_CLICK, KEY_RING_EDITOR, KEY_RING_HOTKEY, KEY_RING_SHAPE, KEY_RING_SIZE, KEY_RING_SLOTS, KEY_SIDE_BUTTON, RingLayer,
    SECTION_QUICK_RING, read_ring_section, shape_token,
};
pub(in crate::config) use records::read_ring;
pub use records::{INNER_SLOTS, RING_SLOTS, RingContent, RingItem, RingPick, RingRecords, ring_record};
pub use suggested::suggested_set;
pub use target::RingTarget;
pub use trust::{carried_ring_trust, made_ring_trust, runs_elevated, untrusted_ring_pick};
