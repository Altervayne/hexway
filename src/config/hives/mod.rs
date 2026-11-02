//! Hives' side of `settings.ini` and `config.ini`: the `[hives]` keys, and
//! the `[hive.*]` records with their members and arrangements, as read and
//! as edited.

// Submodules.
mod arrangement;
mod arrangement_choice;
mod capture;
mod hive;
mod hive_edits;
mod hive_keys;
mod hive_record_edits;
#[cfg(test)]
mod hive_tests;
mod member;
#[cfg(test)]
mod member_heal_tests;
mod screen_capture;

pub use arrangement_choice::choose_arrangement;
pub use capture::{CapturedPlace, CapturedWindow, PixelBox, capture_rect, utc_stamp};
pub(in crate::config) use hive::read_hives;
pub use hive::{HiveRecord, LONGEST_HIVE_NAME};
#[cfg(test)]
pub use hive_edits::add_to_hive;
#[cfg(test)]
pub(in crate::config) use member::MEMBER_KEYS;
pub use hive_edits::{
    ArrangementUnreadable, CaptureContext, NewHive, add_all_to_hive, create_hive, save_arrangement,
};
pub use hive_keys::{EffectiveHives, HiveMode, HivesLayer};
pub(in crate::config) use hive_keys::{
    KEY_DEFAULT_MODE, KEY_MEMBER_TABS, KEY_OUTLINES, KEY_PUT_BACK_HOTKEY, SECTION_HIVES,
    read_hives_section,
};
pub use hive_record_edits::{
    delete_hive, remove_from_hive, set_hive_lead, set_hive_look, set_hive_mode, set_hive_rebuild, set_member_name,
};
pub use member::HiveMember;
pub use screen_capture::SeenScreen;
pub(in crate::config) use screen_capture::record_screens;
