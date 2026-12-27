//! The words of the History groups on Hexsnap's page and on Modules: whether
//! text read from the screen is kept, the space the clipboard-only images take,
//! the way to the history window where it is cleared, and the sheet that says
//! what the history leaves on this PC.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use super::sheet_copy::{Sheet, SheetLine};
use crate::locale::{PluralKey, TextKey};

const GROUP_HISTORY: TextKey = TextKey::new("settings.group.history");

pub const KEEP_TEXT: RowCopy = copy(
    GROUP_HISTORY,
    TextKey::new("settings.row.keep_text.label"),
    TextKey::new("settings.row.keep_text.help"),
    TextKey::new("settings.row.keep_text.keywords"),
)
.with_step(TextKey::new("settings.row.keep_text.step"));

pub const CLIPBOARD_IMAGES: RowCopy = copy(
    GROUP_HISTORY,
    TextKey::new("settings.row.clipboard_images.label"),
    TextKey::new("settings.row.clipboard_images.help"),
    TextKey::new("settings.row.clipboard_images.keywords"),
);
/// The space the clipboard-only images take; the form follows the number of
/// images. `{used}` and `{cap}`: sizes in whole units, `{count}`: the images.
pub const CLIPBOARD_IMAGES_USED: PluralKey<2> =
    PluralKey::new("settings.row.clipboard_images.used", ["used", "cap"]);
/// In its place until the history has been read.
pub const CLIPBOARD_IMAGES_WAITING: TextKey = TextKey::new("settings.row.clipboard_images.waiting");

pub const CLEAR_HISTORY: RowCopy = copy(
    GROUP_HISTORY,
    TextKey::new("settings.row.history_clear.label"),
    TextKey::new("settings.row.history_clear.help"),
    TextKey::new("settings.row.history_clear.keywords"),
)
.with_detail(&HISTORY_SHEET);
/// The button that opens the history window.
pub const MANAGE_HISTORY_BUTTON: TextKey = TextKey::new("settings.button.manage_history");

/// What the history keeps on this PC and what Clear reaches.
pub const HISTORY_SHEET: Sheet = Sheet {
    title: TextKey::new("settings.sheet.history.title"),
    lines: &[
        SheetLine::Text(TextKey::new("settings.sheet.history.kept_text")),
        SheetLine::Text(TextKey::new("settings.sheet.history.clear")),
        SheetLine::Text(TextKey::new("settings.sheet.history.files")),
        SheetLine::Text(TextKey::new("settings.sheet.history.text_apart")),
        SheetLine::Text(TextKey::new("settings.sheet.history.win_v")),
    ],
};
