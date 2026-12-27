//! Hexway's own update as the person meets it: the state between the worker
//! and the screen, the card at the bar's end, the notes a details window
//! draws, and the line after an update. Drawn and decided here; the windows,
//! the network and Setup are the application's.

// Submodules.
mod card;
mod card_road;
mod card_words;
mod clicks;
mod details;
mod facts;
mod line;
mod notes;
#[cfg(test)]
pub(in crate::ui) mod picture_tests;
mod said;
#[cfg(test)]
pub(in crate::ui) mod sample_tests;
mod shown;
mod state;
#[cfg(test)]
mod answer_tests;
#[cfg(test)]
mod state_tests;
mod words;

pub use card::{UPDATE_CARD_SIZE, UpdateCard};
pub(in crate::ui) use card_words::CardButton;
pub use card_words::{CardFace, card_face};
pub(in crate::ui) use details::DETAILS_WIDTH;
pub use details::{DETAILS_TITLE, DetailsFace, details_face, details_size};
pub use facts::{
    CheckFailure, UpdateAct, UpdateCommand, UpdateEvent, UpdateFailure, UpdateMoment, UpdateWait, Updated,
};
pub use line::{UpdateLine, line_words, update_line_size};
pub(in crate::ui) use notes::{LaidNotes, draw_notes, lay_notes};
pub use shown::{AboutUpdates, CardShown};
pub use state::UpdateState;
pub(in crate::ui) use words::{DETAILS, DOWNLOAD_PAGE, UPDATE, WHAT_IS_NEW, moment_words};
