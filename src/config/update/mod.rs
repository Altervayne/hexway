//! Looking for a newer Hexway, without the network or the screen: the signed
//! `update.txt` and its writer, the version it names, what to make of its
//! answer and when to ask, the card's extract of its notes, the switch in
//! `settings.ini`, and `update.ini`, what this PC remembers between checks.

// Submodules.
mod extract;
mod feed;
mod note_lines;
mod record;
mod rules;
mod switch;
mod version;

pub use extract::card_extract;
pub use feed::{
    MOST_UPDATE_BYTES, SignedUpdate, UPDATE_SIGNATURE_BYTES, UpdateNotice,
};
#[cfg(test)]
pub use feed::signed_update;
pub use note_lines::{NoteLine, note_lines};
pub use record::{
    UpdateRecord, UpdateUnderWay, change_update_record, default_update_folder, default_update_record_path,
    load_update_record, skip_update_version,
};
pub use rules::{CheckRun, Standing, check_due, judge, later_holds};
pub(in crate::config) use switch::{KEY_CHECK, SECTION_UPDATES, read_updates_section};
pub use switch::{EffectiveUpdates, UpdatesLayer};
pub use version::UpdateVersion;
