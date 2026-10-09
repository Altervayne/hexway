//! Why the picker refuses a picture, as a phrase: the imagery worker words
//! nothing itself, and the picker shows the phrase in the language active
//! when the answer comes back. Also the Open dialog's words.

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};
use crate::platform::PictureRefusal;
use crate::ui::copy::Phrase;

const TOO_LARGE: TextKey = TextKey::new("picture.too_large");
const EMPTY: TextKey = TextKey::new("picture.empty");
const TOO_MANY_PIXELS: TextKey = TextKey::new("picture.too_many_pixels");
const NEEDS_CODEC: TextKey = TextKey::new("picture.needs_codec");
const UNREADABLE: TextKey = TextKey::new("picture.unreadable");
const NOT_STORED: TemplateKey<1> = TemplateKey::new("picture.not_stored", ["error"]);
pub(super) const NO_DIALOG: TextKey = TextKey::new("picture.no_dialog");
pub(super) const NO_FOLDER: TextKey = TextKey::new("picture.no_folder");
pub(super) const NOT_NOW: TextKey = TextKey::new("picture.not_now");
/// The Open dialog's title and its two filters' names.
pub(super) const DIALOG_TITLE: TextKey = TextKey::new("picture.dialog.title");
pub(super) const DIALOG_PICTURES: TextKey = TextKey::new("picture.dialog.pictures");
pub(super) const DIALOG_ALL_FILES: TextKey = TextKey::new("picture.dialog.all_files");

/// What the picker says when a picture is refused.
pub(super) fn refusal_phrase(refusal: PictureRefusal) -> Phrase {
    Phrase::new(match refusal {
        PictureRefusal::TooLarge => TOO_LARGE,
        PictureRefusal::Empty => EMPTY,
        PictureRefusal::TooManyPixels => TOO_MANY_PIXELS,
        PictureRefusal::NeedsCodec => NEEDS_CODEC,
        PictureRefusal::Unreadable => UNREADABLE,
    })
}

/// A picture that could not be written to the images folder, and the error
/// the system gave.
pub(super) fn not_stored(error: String) -> Phrase {
    Phrase::new(NOT_STORED).with("error", error)
}
