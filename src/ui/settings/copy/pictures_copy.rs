//! The words of the Pictures rows: unused pictures moved aside, removed ones
//! put back, and what each did.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::{PluralKey, TextKey};

const GROUP_PICTURES: TextKey = TextKey::new("settings.group.pictures");

pub const REMOVE_UNUSED_PICTURES: RowCopy = copy(
    GROUP_PICTURES,
    TextKey::new("settings.row.remove_unused_pictures.label"),
    TextKey::new("settings.row.remove_unused_pictures.help"),
    TextKey::new("settings.row.remove_unused_pictures.keywords"),
);
pub const REMOVE_UNUSED_BUTTON: TextKey = TextKey::new("settings.button.remove_unused_pictures");
pub const RESTORE_PICTURES: RowCopy = copy(
    GROUP_PICTURES,
    TextKey::new("settings.row.restore_pictures.label"),
    TextKey::new("settings.row.restore_pictures.help"),
    TextKey::new("settings.row.restore_pictures.keywords"),
);
pub const RESTORE_PICTURES_BUTTON: TextKey = TextKey::new("settings.button.restore_pictures");

/// Unused pictures moved aside.
pub const PICTURES_MOVED: PluralKey<0> = PluralKey::new("settings.pictures.moved", []);
pub const PICTURES_NONE_UNUSED: TextKey = TextKey::new("settings.pictures.none_unused");
/// Removed pictures put back.
pub const PICTURES_RESTORED: PluralKey<0> = PluralKey::new("settings.pictures.restored", []);
pub const PICTURES_NONE_HELD: TextKey = TextKey::new("settings.pictures.none_held");
/// A held picture another one stands in the way of.
pub const PICTURES_KEPT_ASIDE: PluralKey<0> = PluralKey::new("settings.pictures.kept_aside", []);
pub const PICTURES_NOT_MOVED: TextKey = TextKey::new("settings.pictures.not_moved");
/// Held pictures that could not be put back.
pub const PICTURES_NOT_RESTORED: PluralKey<0> = PluralKey::new("settings.pictures.not_restored", []);
/// A line with how many held pictures were deleted after it.
pub const PICTURES_EXPIRED: PluralKey<1> = PluralKey::new("settings.pictures.expired", ["line"]);
