//! Screens' side of `settings.ini`: the `[screen.<id>]` records and how they
//! are matched to the screens connected now, the `[bar.<id>]` record each
//! screen's bar may have, the bar keys a record and a `config.ini` monitor
//! section share, and `[screens]`.

// Submodules.
mod bar_edits;
mod bar_key;
mod bar_keys;
mod bar_lineup;
mod bar_modules;
mod bar_move;
mod bar_record;
mod pop_out_keys;
mod screen_match;
mod screen_record;
mod screens_section;
mod zone_report;

pub use bar_edits::{BarEdit, BarTarget, IdContext, bar_edit_operations, forget_screen};
pub use bar_keys::{BarKey, BarKeys, BarProfile};
pub use bar_lineup::BarLineup;
pub use bar_modules::{BarModule, BarModules, BarZone};
pub use bar_move::{MoveBars, move_bar_operations};
#[cfg(test)]
pub use bar_modules::{BarZones, ZoneEntry, zone_text};
#[cfg(test)]
pub(in crate::config) use bar_modules::parse_zone;
pub(in crate::config) use bar_keys::{BAR_KEYS, BarFallbacks, read_bar_keys};
pub use bar_record::BarRecord;
pub use pop_out_keys::{BarVisibility, HiddenLook, IslandsReveal, PopOutSettings};
pub(in crate::config) use bar_record::read_bars;
pub use screen_match::{
    ConnectedScreen, ScreenBox, ScreenPosition, match_screens, nearest_open_edge, nearest_toward,
    position_of, touching_screen,
};
pub use screen_record::ScreenRecord;
pub(in crate::config) use screen_record::read_screens;
pub use screens_section::{HotkeyScreen, NewScreens};
pub(in crate::config) use screens_section::{
    KEY_HOTKEY_SCREEN, KEY_NEW_SCREENS, SECTION_SCREENS, read_screens_section,
};
