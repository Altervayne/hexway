//! Why a recorded shortcut is refused, and whose it already is. Each owner
//! has whole sentences of its own rather than a verb fitted into one.

// -- Crate Imports --
use crate::ui::settings::outcome::HotkeyTarget;

/// A key Windows or other apps keep.
pub const ESCAPE_BELONGS_TO_WINDOWS: &str = "Ctrl+Esc and Ctrl+Shift+Esc belong to Windows.";
pub const ENDS_ON_A_KEY: &str = "A shortcut ends on a letter, a digit, an F key or Space.";
pub const WIN_KEY_STAYS: &str = "The Win key stays Windows'.";
pub const ALTGR_CHARACTER: &str =
    "Ctrl+Alt+{key} types a character on keyboards with AltGr. Try Ctrl+Shift+{key}.";
pub const F12_FOR_DEBUGGERS: &str = "F12 is kept for debuggers.";
pub const ALT_F4_CLOSES: &str = "Alt+F4 closes windows.";
pub const ALT_SPACE_MENU: &str = "Alt+Space opens the window menu.";
pub const COMMON_SHORTCUT: &str =
    "{chord} is a shortcut in many apps. Hexway would take it from all of them. Add Shift or Alt.";
pub const FUNCTION_KEY_ALONE: &str =
    "{chord} is a shortcut in many apps. Hexway would take it from all of them. Add Ctrl or Shift.";
pub const SPACE_WITH_ONE_MODIFIER: &str =
    "{chord} switches input or completes code in many apps. Add Shift or Alt.";

/// The row's own chord, pressed or recorded again.
pub const ALREADY_THIS_SHORTCUT: &str = "That is this shortcut already.";
pub const TAKEN_BY_ANOTHER_APP: &str =
    "Another app already uses {chord}. Your shortcut stays {current}.";
pub const TAKEN_BY_ANOTHER_APP_NONE: &str =
    "Another app already uses {chord}. This row still has no shortcut.";

/// What one of Hexway's hotkeys already does, said when its chord is recorded
/// for another row or pressed while one records.
pub const HELD_BY_START: &str = "{chord} already opens Start.";
pub const HELD_BY_PUT_BACK: &str = "{chord} already puts windows back.";
pub const HELD_BY_HIVE: &str = "{chord} already brings {hive} forward.";

/// What `owner`'s hotkey already does.
pub fn held_by(owner: &HotkeyTarget) -> &'static str {
    match owner {
        HotkeyTarget::Start => HELD_BY_START,
        HotkeyTarget::PutBack => HELD_BY_PUT_BACK,
        HotkeyTarget::Hive(_) => HELD_BY_HIVE,
    }
}
