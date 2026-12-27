//! Why a recorded shortcut is refused, and whose it already is. Each owner
//! has whole sentences of its own rather than a verb fitted into one.

// -- Crate Imports --
use crate::config::HotkeyChord;
use crate::locale::{TemplateKey, TextKey};
use crate::ui::copy::Phrase;
use crate::ui::settings::outcome::HotkeyTarget;

/// A key Windows or other apps keep.
pub const ESCAPE_BELONGS_TO_WINDOWS: TextKey = TextKey::new("settings.hotkey.escape_is_windows");
pub const ENDS_ON_A_KEY: TextKey = TextKey::new("settings.hotkey.ends_on_a_key");
pub const WIN_KEY_STAYS: TextKey = TextKey::new("settings.hotkey.win_key_stays");
pub const ALTGR_CHARACTER: TemplateKey<1> =
    TemplateKey::new("settings.hotkey.altgr_character", ["key"]);
pub const F12_FOR_DEBUGGERS: TextKey = TextKey::new("settings.hotkey.f12_for_debuggers");
pub const ALT_F4_CLOSES: TextKey = TextKey::new("settings.hotkey.alt_f4_closes");
pub const ALT_SPACE_MENU: TextKey = TextKey::new("settings.hotkey.alt_space_menu");
pub const COMMON_SHORTCUT: TemplateKey<1> =
    TemplateKey::new("settings.hotkey.common_shortcut", ["chord"]);
pub const FUNCTION_KEY_ALONE: TemplateKey<1> =
    TemplateKey::new("settings.hotkey.function_key_alone", ["chord"]);
pub const SPACE_WITH_ONE_MODIFIER: TemplateKey<1> =
    TemplateKey::new("settings.hotkey.space_with_one_modifier", ["chord"]);

/// The row's own chord, pressed or recorded again.
pub const ALREADY_THIS_SHORTCUT: TextKey = TextKey::new("settings.hotkey.already_this");
pub const TAKEN_BY_ANOTHER_APP: TemplateKey<2> =
    TemplateKey::new("settings.hotkey.taken_by_another_app", ["chord", "current"]);
pub const TAKEN_BY_ANOTHER_APP_NONE: TemplateKey<1> =
    TemplateKey::new("settings.hotkey.taken_by_another_app_none", ["chord"]);

/// What one of Hexway's hotkeys already does, said when its chord is recorded
/// for another row or pressed while one records.
const HELD_BY_START: TemplateKey<1> = TemplateKey::new("settings.hotkey.held_by_start", ["chord"]);
const HELD_BY_PUT_BACK: TemplateKey<1> =
    TemplateKey::new("settings.hotkey.held_by_put_back", ["chord"]);
const HELD_BY_QUIET: TemplateKey<1> = TemplateKey::new("settings.hotkey.held_by_quiet", ["chord"]);
const HELD_BY_TRAY: TemplateKey<1> = TemplateKey::new("settings.hotkey.held_by_tray", ["chord"]);
const HELD_BY_DOCK_STEP: TemplateKey<1> = TemplateKey::new("settings.hotkey.held_by_dock_step", ["chord"]);
const HELD_BY_HISTORY: TemplateKey<1> = TemplateKey::new("settings.hotkey.held_by_history", ["chord"]);
const HELD_BY_RING: TemplateKey<1> = TemplateKey::new("settings.hotkey.held_by_ring", ["chord"]);
const HELD_BY_MEASURE: TemplateKey<1> = TemplateKey::new("settings.hotkey.held_by_measure", ["chord"]);
const HELD_BY_PICK: TemplateKey<1> = TemplateKey::new("settings.hotkey.held_by_pick", ["chord"]);
const HELD_BY_SNAP: TemplateKey<1> = TemplateKey::new("settings.hotkey.held_by_snap", ["chord"]);
/// Hexsnap's hotkey, as the history names a step that sets it.
pub const SNAP_HOTKEY_STEP: TextKey = TextKey::new("settings.hotkey.snap_step");
const HELD_BY_BOARD: TemplateKey<1> = TemplateKey::new("settings.hotkey.held_by_board", ["chord"]);
/// Hexboard's hotkey, as a refusal and the history name it.
pub const BOARD_HOTKEY_STEP: TextKey = TextKey::new("settings.hotkey.board_step");
const HELD_BY_HIVE: TemplateKey<2> =
    TemplateKey::new("settings.hotkey.held_by_hive", ["chord", "hive"]);
const HELD_BY_ROUTINE: TemplateKey<2> =
    TemplateKey::new("settings.hotkey.held_by_routine", ["chord", "routine"]);

/// What `owner`'s hotkey already does with `chord`, a hive's naming
/// `hive_name`.
pub fn held_by(owner: &HotkeyTarget, chord: HotkeyChord, hive_name: &str) -> Phrase {
    match owner {
        HotkeyTarget::Start => Phrase::new(HELD_BY_START),
        HotkeyTarget::PutBack => Phrase::new(HELD_BY_PUT_BACK),
        HotkeyTarget::Quiet => Phrase::new(HELD_BY_QUIET),
        HotkeyTarget::Tray => Phrase::new(HELD_BY_TRAY),
        HotkeyTarget::DockStep => Phrase::new(HELD_BY_DOCK_STEP),
        HotkeyTarget::History => Phrase::new(HELD_BY_HISTORY),
        HotkeyTarget::QuickRing => Phrase::new(HELD_BY_RING),
        HotkeyTarget::Measure => Phrase::new(HELD_BY_MEASURE),
        HotkeyTarget::Pick => Phrase::new(HELD_BY_PICK),
        HotkeyTarget::Snap => Phrase::new(HELD_BY_SNAP),
        HotkeyTarget::Clipboard => Phrase::new(HELD_BY_BOARD),
        HotkeyTarget::Hive(_) => Phrase::new(HELD_BY_HIVE).with("hive", hive_name),
        HotkeyTarget::Routine(_) => Phrase::new(HELD_BY_ROUTINE).with("routine", hive_name),
    }
    .with_chord("chord", chord)
}
