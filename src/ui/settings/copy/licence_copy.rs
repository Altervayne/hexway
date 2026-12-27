//! The words of About's Licences group: Hexway's licence, the third-party
//! notices and the source code, with the reason the files' rows wait on a
//! copy that came without them.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::TextKey;

const GROUP_LICENCES: TextKey = TextKey::new("settings.group.licences");

pub const LICENCE: RowCopy = copy(
    GROUP_LICENCES,
    TextKey::new("settings.row.licence.label"),
    TextKey::new("settings.row.licence.help"),
    TextKey::new("settings.row.licence.keywords"),
);
pub const THIRD_PARTY: RowCopy = copy(
    GROUP_LICENCES,
    TextKey::new("settings.row.third_party.label"),
    TextKey::new("settings.row.third_party.help"),
    TextKey::new("settings.row.third_party.keywords"),
);
/// Why both wait: this copy's folder does not hold the file.
pub const NO_LICENCE_FILE: TextKey = TextKey::new("settings.row.licence.not_there");

pub const SOURCE_CODE: RowCopy = copy(
    GROUP_LICENCES,
    TextKey::new("settings.row.source.label"),
    TextKey::new("settings.row.source.help"),
    TextKey::new("settings.row.source.keywords"),
);
