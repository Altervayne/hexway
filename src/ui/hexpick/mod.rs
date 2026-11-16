//! Hexpick, the colour picker, as drawn: its overlay on each screen with the
//! loupe and the instrument bar (`pick_overlay`), the text a picked colour is
//! copied as (`colour_text`), and the colour history window: its body
//! (`history_window`) with the formats card (`formats`), the favourites and
//! history list (`colour_list`) and the contrast card (`contrast`).

// Submodules.
mod colour_list;
mod colour_text;
mod contrast;
mod formats;
mod history_window;
mod pick_overlay;

pub use colour_list::list_height;
pub use colour_text::colour_text;
pub use contrast::{marks_between, partner_of};
pub use formats::{FORMAT_ROW, FORMATS};
#[cfg(test)]
pub use history_window::Group;
pub use history_window::{
    HISTORY_SIZE, HistoryState, HistoryTarget, MINIMUM_HEIGHT, Scene, colour_in_format, draw_history_body,
    list_rect,
};
pub use pick_overlay::{PickControl, PickPainter, PickScreen, pick_control, pick_shortcut};
