//! The window list's surfaces off the bar: the preview and the picker (an
//! app's windows, as cards with live thumbnails or as a list), the menus, and
//! the overflow list. A preview never takes the focus; the others take it
//! after the click or key that opens them, and close on Esc, on a click away,
//! or on any bar.

// Submodules.
mod card_draw;
mod cards;
mod flyout;
mod flyout_draw;
mod flyout_input;
mod flyout_row_draw;
mod preview_mode;
mod rows;

pub use cards::CardLayout;
pub use flyout::{FlyoutChoice, FlyoutKey, FlyoutKind, FlyoutOutcome, FlyoutPointer, WindowFlyout};
pub use rows::{FlyoutRow, MenuAction};
