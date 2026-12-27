//! The words of About's two update rows: what the last check said, and the
//! switch that has Hexway look for updates by itself.

// -- Crate Imports --
use super::installation_copy::GROUP_INSTALLATION;
use super::row_copy::{RowCopy, copy};
use crate::locale::{TemplateKey, TextKey};

/// Its help says what the last check found, from the update's state.
pub const UPDATES: RowCopy = RowCopy {
    help: None,
    ..copy(
        GROUP_INSTALLATION,
        TextKey::new("settings.row.updates.label"),
        UPDATES_NEVER,
        TextKey::new("settings.row.updates.keywords"),
    )
};
pub const UPDATES_NEVER: TextKey = TextKey::new("settings.row.updates.never");
pub const UPDATES_ASKING: TextKey = TextKey::new("settings.row.updates.asking");
pub const UPDATES_UP_TO_DATE: TemplateKey<1> = TemplateKey::new("settings.row.updates.up_to_date", ["when"]);
pub const UPDATES_LAST: TemplateKey<1> = TemplateKey::new("settings.row.updates.last", ["when"]);
pub const UPDATES_FOUND: TemplateKey<2> = TemplateKey::new("settings.row.updates.found", ["version", "when"]);
pub const UPDATES_AVAILABLE: TemplateKey<1> = TemplateKey::new("settings.row.updates.available", ["version"]);
pub const UPDATES_ELSEWHERE: TemplateKey<1> = TemplateKey::new("settings.row.updates.elsewhere", ["version"]);
pub const UPDATES_SKIPPED: TemplateKey<1> = TemplateKey::new("settings.row.updates.skipped", ["version"]);
pub const UPDATES_FAILED: TemplateKey<2> = TemplateKey::new("settings.row.updates.failed", ["when", "reason"]);
pub const UPDATES_NOTHING_YET: TextKey = TextKey::new("settings.row.updates.nothing_yet");
pub const UPDATES_NO_CONNECTION: TextKey = TextKey::new("settings.row.updates.reason_connection");
pub const UPDATES_PROXY: TextKey = TextKey::new("settings.row.updates.reason_proxy");
pub const UPDATES_NOT_SIGNED: TextKey = TextKey::new("settings.row.updates.reason_signature");
pub const UPDATES_STALE: TextKey = TextKey::new("settings.row.updates.reason_stale");
pub const UPDATES_UPDATED: TemplateKey<2> = TemplateKey::new("settings.row.updates.updated", ["running", "when"]);
pub const CHECK_FOR_UPDATES: TextKey = TextKey::new("settings.button.check_for_updates");

pub const LOOK_FOR_UPDATES: RowCopy = RowCopy {
    step: Some(TextKey::new("settings.row.look_for_updates.step")),
    ..copy(
        GROUP_INSTALLATION,
        TextKey::new("settings.row.look_for_updates.label"),
        TextKey::new("settings.row.look_for_updates.help"),
        TextKey::new("settings.row.look_for_updates.keywords"),
    )
};
