//! Screens' side of `settings.ini`: the `[screen.<id>]` records and how they
//! are matched to the screens connected now.

// Submodules.
mod screen_match;
mod screen_record;

pub use screen_match::{
    ConnectedScreen, ScreenBox, ScreenPosition, match_screens, nearest_toward, position_of,
};
pub use screen_record::ScreenRecord;
pub(in crate::config) use screen_record::read_screens;
