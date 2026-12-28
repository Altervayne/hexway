//! The notch that hangs from the middle of a dock's top bar, and the shelf it
//! carries. The bar and what hangs from it are one shape, one ground and one
//! line (`outline`, `skin`); on the bar's own row stand cells, one per thing
//! the notch carries (`cells`), and under the line it says what the pointer
//! rests on. Opened, the same shape holds a card: a head row and a slot per
//! file (`card`, `slots`). The application owns the window: it says what is on
//! the shelf and where the pointer is, asks how long until the next frame,
//! draws, and does what the card asks for.

// Submodules.
mod card;
mod card_draw;
mod card_ink;
#[cfg(test)]
mod card_drag_tests;
#[cfg(test)]
mod card_images_tests;
#[cfg(test)]
mod card_tests;
mod cells;
mod detail;
mod file_name;
mod notch;
mod notch_draw;
#[cfg(test)]
mod notch_tests;
mod open;
mod outline;
mod receive;
#[cfg(test)]
mod receive_tests;
mod rows;
#[cfg(test)]
mod rows_tests;
mod skin;
mod slots;
mod spring;
mod words;

pub use card::{CardAct, CardNotice};
pub use detail::{ShelfFacts, shelf_detail};
pub use notch::{NotchFrame, ShelfNotch};
pub use open::{ShelfContent, CardKey, CardOutcome, CardPointer};
pub use outline::NOTCH_REST_WIDTH;
pub use slots::ShelfSlot;
pub use words::ShelfSummary;
