//! Freezing the screens: each screen's pixels grabbed through GDI
//! (`screen_grab`), after the compositor has drawn Hexway's hidden surfaces
//! out of the desktop (`dwm_flush`), and which screens show HDR (`hdr`),
//! which a grab cannot hold. What a capture becomes is here too: a PNG and
//! thumbnails (`png_output`), the clipboard's image formats
//! (`clipboard_image`), those of an image kept in the clipboard history
//! (`image_blocks`) and the folders it is saved to by default
//! (`screenshots_folder`).

// Submodules.
mod clipboard_image;
mod dwm_flush;
mod hdr;
mod image_blocks;
mod png_output;
mod screen_grab;
mod screenshots_folder;

pub use dwm_flush::flush_composition;
pub use hdr::hdr_screens;
pub use screen_grab::{GrabFailure, grab_screen};
pub use clipboard_image::{CopyFailure, copy_image, copy_image_unlisted};
pub(super) use clipboard_image::{CLIPBOARD_HELD, open_with_retries, open_with_schedule};
pub use image_blocks::image_blocks;
pub use png_output::{encode_image, scale_image};
pub use screenshots_folder::{
    default_recordings_folder, default_screenshots_folder, existing_recordings_folder, shown_recordings_folder,
    shown_screenshots_folder,
};
