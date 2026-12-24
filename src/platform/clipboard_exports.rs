//! What the layers above use of the clipboard: what is copied and pasted
//! (`clipboard`), pictures included (`capture`), the watch over it
//! (`clipboard_watch`), and the keys its history is sealed with (`seal`).

pub use super::capture::{CopyFailure, copy_image, copy_image_unlisted};
pub use super::clipboard::{clipboard_sequence, copy_file, copy_text, copy_text_local, paste_text};
pub use super::clipboard_watch::{
    Capture, CapturedFormat, Captures, ClipboardFormat, ClipboardWatch, WatchOrder, WatchRefused, WatchRules,
};
pub use super::seal::AccountKeys;
