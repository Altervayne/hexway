//! The window list's surfaces off the bar: the picker (an app's windows), the
//! menus, and the overflow list. Each takes the focus after the click or key
//! that opens it, and closes on Esc, on a click away, or on any bar.

// Submodules.
mod flyout;
mod flyout_draw;
mod flyout_input;
mod flyout_row_draw;
mod rows;

pub use flyout::{FlyoutChoice, FlyoutKey, FlyoutKind, FlyoutOutcome, FlyoutPointer, WindowFlyout};
pub use rows::{FlyoutRow, MenuAction};
