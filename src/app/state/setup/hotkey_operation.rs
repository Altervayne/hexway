//! The store operation giving one of Hexway's hotkeys a chord, or none:
//! Start's and put back's are settings keys, a hive's and a routine's a key
//! of their record, removed when it holds none. The pick and measure
//! hotkeys are keys of Hexpick's file, not Hexway's, and Hexsnap's and
//! Hexboard's each a key of its own file.

// -- Crate Imports --
use crate::config::{Edit, HexboardKey, HexpickKey, HexsnapKey, HotkeySetting, StoreOperation};
use crate::ui::HotkeyTarget;

/// The operation that gives `target` the hotkey `setting`. A hive or a
/// routine with none loses its key.
pub(in crate::app::state) fn hotkey_operation(
    target: &HotkeyTarget,
    setting: HotkeySetting,
) -> StoreOperation {
    match (target, setting) {
        (HotkeyTarget::Start, _) => Edit::StartHotkey(setting).operation(),
        (HotkeyTarget::PutBack, _) => Edit::PutBackHotkey(setting).operation(),
        (HotkeyTarget::Quiet, _) => Edit::QuietHotkey(setting).operation(),
        (HotkeyTarget::Tray, _) => Edit::TrayHotkey(setting).operation(),
        (HotkeyTarget::DockStep, _) => Edit::StepHotkey(setting).operation(),
        (HotkeyTarget::History, _) => Edit::HistoryHotkey(setting).operation(),
        (HotkeyTarget::QuickRing, _) => Edit::RingHotkey(setting).operation(),
        (HotkeyTarget::Measure, _) => hexpick_operation(HexpickKey::RulerHotkey, setting),
        (HotkeyTarget::Pick, _) => hexpick_operation(HexpickKey::PickerHotkey, setting),
        (HotkeyTarget::Snap, HotkeySetting::Off) => HexsnapKey::Hotkey.removal(),
        (HotkeyTarget::Snap, HotkeySetting::Chord(_)) => HexsnapKey::Hotkey.operation(&setting.canonical_text()),
        (HotkeyTarget::Clipboard, HotkeySetting::Off) => HexboardKey::Hotkey.removal(),
        (HotkeyTarget::Clipboard, HotkeySetting::Chord(_)) => HexboardKey::Hotkey.operation(&setting.canonical_text()),
        (HotkeyTarget::Hive(id), HotkeySetting::Off) => StoreOperation::RemoveKey {
            section: format!("hive.{id}"),
            key: "hotkey".to_owned(),
        },
        (HotkeyTarget::Hive(id), HotkeySetting::Chord(_)) => StoreOperation::SetKey {
            section: format!("hive.{id}"),
            key: "hotkey".to_owned(),
            value: setting.canonical_text(),
        },
        (HotkeyTarget::Routine(id), HotkeySetting::Off) => StoreOperation::RemoveKey {
            section: format!("routine.{id}"),
            key: "hotkey".to_owned(),
        },
        (HotkeyTarget::Routine(id), HotkeySetting::Chord(_)) => StoreOperation::SetKey {
            section: format!("routine.{id}"),
            key: "hotkey".to_owned(),
            value: setting.canonical_text(),
        },
    }
}

/// The operation giving a key of Hexpick's file the hotkey `setting`: none
/// is the key's default, so it is taken out.
fn hexpick_operation(key: HexpickKey, setting: HotkeySetting) -> StoreOperation {
    match setting {
        HotkeySetting::Off => key.removal(),
        HotkeySetting::Chord(_) => key.operation(&setting.canonical_text()),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::hotkey_operation;
    use crate::config::{HexboardKey, HexsnapKey, HotkeyChord, HotkeySetting, StoreOperation};
    use crate::ui::HotkeyTarget;

    #[test]
    fn hexsnap_s_shortcut_is_set_by_its_key_and_none_takes_the_key_away() {
        let off = hotkey_operation(&HotkeyTarget::Snap, HotkeySetting::Off);
        assert_eq!(off, StoreOperation::RemoveKey { section: "capture".to_owned(), key: "hotkey".to_owned() });
        assert_eq!(off, HexsnapKey::Hotkey.removal());
        let chord = HotkeySetting::Chord(HotkeyChord::DEFAULT);
        assert_eq!(hotkey_operation(&HotkeyTarget::Snap, chord), HexsnapKey::Hotkey.operation(&chord.canonical_text()));
        assert!(matches!(hotkey_operation(&HotkeyTarget::Pick, HotkeySetting::Off), StoreOperation::RemoveKey { .. }));
        assert_eq!(hotkey_operation(&HotkeyTarget::Clipboard, chord), HexboardKey::Hotkey.operation(&chord.canonical_text()));
        assert_eq!(hotkey_operation(&HotkeyTarget::Clipboard, HotkeySetting::Off), HexboardKey::Hotkey.removal());
    }
}
