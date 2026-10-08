//! Hives' side of `settings.ini` and `config.ini`: the `[hives]` keys.

// Submodules.
mod hive_keys;

pub use hive_keys::HivesLayer;
pub(in crate::config) use hive_keys::{
    KEY_DEFAULT_MODE, KEY_MEMBER_TABS, KEY_OUTLINES, KEY_PUT_BACK_HOTKEY, SECTION_HIVES,
    read_hives_section,
};
