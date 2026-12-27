//! The words of the notch and the shelf it carries. A file's name is a value,
//! never a word here.

// -- Crate Imports --
use crate::locale::{PluralKey, TemplateKey, TextKey};

/// What the notch calls the shelf.
pub const SHELF_NAME: TextKey = TextKey::new("shelf.name");
/// What the shelf holds: nothing, or how many files. {name}: the one put on it
/// last.
pub const SHELF_EMPTY: TextKey = TextKey::new("shelf.empty");
pub const SHELF_FILES: PluralKey<1> = PluralKey::new("shelf.files", ["name"]);

/// What the open card's buttons do.
pub const SHELF_ADD: TextKey = TextKey::new("shelf.add");
pub const SHELF_PASTE: TextKey = TextKey::new("shelf.paste");
pub const SHELF_CLEAR: TextKey = TextKey::new("shelf.clear");
pub const SHELF_UNDO: TextKey = TextKey::new("shelf.undo");
/// The caption of the dialog "Add files" opens.
pub const SHELF_ADD_TITLE: TextKey = TextKey::new("shelf.add_title");

/// What the tile under a drag of files says.
pub const SHELF_KEEP: TextKey = TextKey::new("shelf.keep");

/// What just happened, said in the place of the name.
pub const SHELF_CLEARED: TextKey = TextKey::new("shelf.cleared");
pub const SHELF_REMOVED: TextKey = TextKey::new("shelf.removed");
pub const SHELF_FILES_ONLY: TextKey = TextKey::new("shelf.files_only");
pub const SHELF_NOT_KEPT: TextKey = TextKey::new("shelf.not_kept");
pub const SHELF_NOT_DROPPED: TextKey = TextKey::new("shelf.not_dropped");
pub const SHELF_NOT_READ: TextKey = TextKey::new("shelf.not_read");
pub const SHELF_NOT_SAVED: TextKey = TextKey::new("shelf.not_saved");
/// A dropped file lies in the temp folder.
pub const SHELF_TEMPORARY: TextKey = TextKey::new("shelf.temporary");
/// Dropped files that would not stay, and of which no copy was kept.
pub const SHELF_NOT_COPIED: PluralKey<0> = PluralKey::new("shelf.not_copied", []);
/// {limit}: the largest file that is copied.
pub const SHELF_TOO_LARGE: TemplateKey<1> = TemplateKey::new("shelf.too_large", ["limit"]);
/// In the place of what the shelf holds while its own list cannot be read.
pub const SHELF_UNREAD: TextKey = TextKey::new("shelf.unread");
/// {limit}: the most files the shelf holds.
pub const SHELF_FULL: TemplateKey<1> = TemplateKey::new("shelf.full", ["limit"]);

/// The line under a file's name: its size and when it was put on the shelf,
/// or that it is gone.
pub const SHELF_MISSING: TextKey = TextKey::new("shelf.missing");
pub const SHELF_DRIVE_ABSENT: TextKey = TextKey::new("shelf.drive_absent");
pub const SHELF_DETAIL: TemplateKey<2> = TemplateKey::new("shelf.detail", ["size", "age"]);
pub const SHELF_NOW: TextKey = TextKey::new("shelf.now");
pub const SHELF_MINUTES: TemplateKey<1> = TemplateKey::new("shelf.minutes", ["value"]);
pub const SHELF_HOURS: TemplateKey<1> = TemplateKey::new("shelf.hours", ["value"]);
pub const SHELF_YESTERDAY: TextKey = TextKey::new("shelf.yesterday");
