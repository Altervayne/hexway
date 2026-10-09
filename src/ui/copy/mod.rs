//! The words Hexway shows, kept apart from the code that draws and decides:
//! each surface's copy is a table of named text, a sentence with a variable
//! part is one whole template with named placeholders, and a count picks a
//! whole phrase. Keys and values of the ini files, and developer lines on
//! stderr, are not copy and stay where they are.

// Submodules.
mod action_names;
mod key_names;
mod menu_names;
mod phrase;
mod plural;
mod template;

pub use action_names::QUICK_ACTIONS;
pub use key_names::{KEY_ALT, KEY_CTRL, KEY_SHIFT, KEY_SPACE, KEY_WIN, chord_keys};
pub use menu_names::{CLOSE_WINDOW, HEXWAY_SETTINGS, TASK_MANAGER};
pub use phrase::Phrase;
pub use plural::Plural;
pub use template::fill;
