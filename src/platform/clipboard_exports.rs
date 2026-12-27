//! What the layers above use of the clipboard: what is copied and pasted
//! (`clipboard`), pictures included (`capture`), the watch over it
//! (`clipboard_watch`), what puts an item of its history back and pastes it
//! (`paste_keys`), and the keys that history is sealed with (`seal`).

pub use super::capture::{CopyFailure, copy_image, copy_image_unlisted, image_blocks};
pub use super::clipboard::{PastedFiles, clipboard_sequence, copy_file, copy_text, copy_text_local, copy_text_unkept, paste_files, paste_text};
pub use super::clipboard::windows_history::windows_history_is_on;
pub use super::clipboard_watch::{
    Capture, CapturedFormat, Captures, ClipboardFormat, ClipboardWatch, WatchOrder, WatchRefused, WatchRules, WriteAnswer,
    WriteFailure, WriteOrder,
};
pub use super::paste_keys::{PasteRefused, escape_key_held, press_paste, win_key_held};
pub use super::path_probe::drop_missing_paths;
pub use super::seal::AccountKeys;
