//! What a step of operations asks of the running app, decided from the
//! operations alone. Start's own records (pages, folders, tiles, commands,
//! routine steps) ask for nothing beyond Start's own refresh. The person's
//! icons for apps ask the window lists to show their apps again. Start's own
//! keys (the side panel, the layout lock and the account), the quick ring's,
//! which its next opening reads, and routines, whose shortcuts the hotkeys
//! follow, ask for the settings to be resolved again, in place: no bar moves and
//! nothing closes. Anything else may move or restyle a bar, so it asks for a
//! reconcile.

// -- Crate Imports --
use super::operation::StoreOperation;
use crate::config::look::SettingKey;
use crate::config::records::{RecordClass, record_class_of};
use crate::config::ring::{KEY_RING_SLOTS, SECTION_QUICK_RING};

/// What a step asks of the running app, least to most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SettingsEffect {
    /// Start's own refresh is all it takes.
    Nothing,
    /// The window lists show their apps again, with the icons chosen now.
    Icons,
    /// Resolve the settings again, in place.
    Resolve,
    /// Resolve the settings and put every bar right.
    Reconcile,
}

/// The keys only Start or the quick ring reads, the ring's shortcut among
/// them: no bar shows any of them.
const UNSHOWN_KEYS: [SettingKey; 16] = [
    SettingKey::StartSide,
    SettingKey::StartSideItems,
    SettingKey::StartLockLayout,
    SettingKey::StartTerminal,
    SettingKey::AccountAlias,
    SettingKey::AccountPicture,
    SettingKey::AccountPictureFocus,
    SettingKey::AccountPictureZoom,
    SettingKey::AccountLayout,
    SettingKey::AccountNotchSize,
    SettingKey::RingHotkey,
    SettingKey::RingSideButton,
    SettingKey::RingMouseClick,
    SettingKey::RingShape,
    SettingKey::RingSize,
    SettingKey::RingEditor,
];

/// What `operations` ask for: the most any one of them does.
pub fn effect_of(operations: &[StoreOperation]) -> SettingsEffect {
    operations
        .iter()
        .map(operation_effect)
        .max()
        .unwrap_or(SettingsEffect::Nothing)
}

fn operation_effect(operation: &StoreOperation) -> SettingsEffect {
    let (section, key) = match operation {
        StoreOperation::SetKey { section, key, .. }
        | StoreOperation::RemoveKey { section, key } => (section.as_str(), Some(key.as_str())),
        StoreOperation::InsertRecord { section, .. } | StoreOperation::RemoveRecord { section } => {
            (section.as_str(), None)
        }
    };
    match record_class_of(section) {
        Some(RecordClass::Routine) => SettingsEffect::Resolve,
        Some(RecordClass::AppIcon) => SettingsEffect::Icons,
        Some(
            RecordClass::Page
            | RecordClass::Folder
            | RecordClass::Tile
            | RecordClass::Label
            | RecordClass::Container
            | RecordClass::Tab
            | RecordClass::Command
            | RecordClass::RoutineStep
            | RecordClass::RingItem
            | RecordClass::RingInner,
        ) => SettingsEffect::Nothing,
        Some(_) => SettingsEffect::Reconcile,
        None => {
            // The ring's slot count is read with its items, and as they are.
            let ring = section.eq_ignore_ascii_case(SECTION_QUICK_RING);
            if ring && key.is_some_and(|key| key.eq_ignore_ascii_case(KEY_RING_SLOTS)) {
                return SettingsEffect::Nothing;
            }
            // The retired `band` goes with every write of the side panel.
            let retired = section.eq_ignore_ascii_case("start") && key.is_some_and(|key| key.eq_ignore_ascii_case("band"));
            let resolves = retired
                || UNSHOWN_KEYS.iter().any(|own| {
                    own.section().eq_ignore_ascii_case(section)
                        && key.is_some_and(|key| own.name().eq_ignore_ascii_case(key))
                });
            if resolves {
                SettingsEffect::Resolve
            } else {
                SettingsEffect::Reconcile
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SettingsEffect, effect_of};
    use crate::config::settings::operation::StoreOperation;

    fn set(section: &str, key: &str) -> StoreOperation {
        StoreOperation::SetKey {
            section: section.to_owned(),
            key: key.to_owned(),
            value: "x".to_owned(),
        }
    }

    fn insert(section: &str) -> StoreOperation {
        StoreOperation::InsertRecord {
            section: section.to_owned(),
            lines: vec![format!("[{section}]")],
            after: None,
        }
    }

    #[test]
    fn starts_own_keys_resolve_in_place_and_bar_keys_reconcile() {
        assert_eq!(effect_of(&[set("start", "band")]), SettingsEffect::Resolve);
        assert_eq!(
            effect_of(&[set("START", "Lock_Layout")]),
            SettingsEffect::Resolve
        );
        assert_eq!(
            effect_of(&[set("start", "hotkey")]),
            SettingsEffect::Reconcile
        );
        assert_eq!(
            effect_of(&[set("look", "thickness")]),
            SettingsEffect::Reconcile
        );
        assert_eq!(
            effect_of(&[set("routine.r", "hotkey")]),
            SettingsEffect::Resolve
        );
        assert_eq!(
            effect_of(&[set("bar.b", "edge")]),
            SettingsEffect::Reconcile
        );
        assert_eq!(effect_of(&[insert("screen.s")]), SettingsEffect::Reconcile);
        assert_eq!(effect_of(&[insert("pin.p")]), SettingsEffect::Reconcile);
    }

    #[test]
    fn the_quick_ring_s_keys_resolve_in_place_and_no_bar_moves() {
        for key in ["hotkey", "side_button", "mouse_click", "shape", "size", "editor"] {
            assert_eq!(effect_of(&[set("quick_ring", key)]), SettingsEffect::Resolve, "{key}");
        }
        assert_eq!(effect_of(&[set("quick_ring", "slots")]), SettingsEffect::Nothing, "as an item record");
        assert_eq!(effect_of(&[set("history", "hotkey")]), SettingsEffect::Reconcile, "the others stay as they were");
    }

    #[test]
    fn starts_own_records_ask_nothing_and_the_most_any_asks_wins() {
        let layout = [insert("page.p"), insert("tile.t"), set("folder.f", "name")];
        assert_eq!(effect_of(&layout), SettingsEffect::Nothing);
        let band = [insert("command.c"), set("start", "band")];
        assert_eq!(effect_of(&band), SettingsEffect::Resolve);
        let mixed = [set("start", "band"), set("look", "form")];
        assert_eq!(effect_of(&mixed), SettingsEffect::Reconcile);
        assert_eq!(effect_of(&[]), SettingsEffect::Nothing);
    }
}
