//! The settings-key half of an import: the Look and Bar keys a setup file
//! sets or leaves out, and its shortcuts as the chord screen lets them
//! through.

// -- Crate Imports --
use super::import::{ImportPlan, LeftOut};
use super::import_chords::{ChordHolder, ChordScreen};
use super::{BundlePart, STAYS_LOCAL, key_part};
use crate::config::ini::IniDocument;
use crate::config::look::SettingKey;
use crate::config::settings::{SettingsStore, StoreOperation, older_name_removal};

/// The Look and Bar keys made the setup's own, and its shortcuts as the
/// screen lets them through.
pub(super) fn singleton_operations(
    store: &SettingsStore,
    document: &IniDocument,
    parts: &[BundlePart],
    chords: &mut ChordScreen,
    plan: &mut ImportPlan,
) {
    for key in SettingKey::ALL {
        let value = document
            .section(key.section())
            .and_then(|section| key.winning_value(|name| section.entry(name), |entry| entry.value.as_str()))
            .map(|entry| entry.value.trim().to_owned())
            .filter(|value| !value.is_empty());
        let Some(part) = key_part(key).filter(|part| parts.contains(part)) else {
            // A key that stays on this PC is counted as left out, never named.
            if STAYS_LOCAL.contains(&key) && value.is_some() {
                plan.leave_out(LeftOut::NotCarried, 1);
            }
            continue;
        };
        let section = key.section().to_owned();
        let name = key.name().to_owned();
        let value = match (part, value) {
            (BundlePart::Keyboard, Some(value)) => {
                let holder = match key {
                    SettingKey::StartHotkey => ChordHolder::Start,
                    SettingKey::QuietHotkey => ChordHolder::Quiet,
                    SettingKey::TrayHotkey => ChordHolder::Tray,
                    SettingKey::StepHotkey => ChordHolder::DockStep,
                    SettingKey::HistoryHotkey => ChordHolder::History,
                    SettingKey::RingHotkey => ChordHolder::QuickRing,
                    _ => ChordHolder::PutBack,
                };
                chords.take(holder, &value, &mut plan.left_out)
            }
            (BundlePart::Look | BundlePart::Bar, value) => value,
            _ => continue,
        };
        let operation = match value {
            Some(value) if store.setting_text(key).as_deref() != Some(value.as_str()) => {
                StoreOperation::SetKey {
                    section,
                    key: name,
                    value,
                }
            }
            // A setup without the mode keeps the person's: Look is replaced
            // whole, but the ground stays the person's own choice.
            None if key == SettingKey::Mode && store.setting_text(key).is_some() => {
                plan.kept_mode = true;
                continue;
            }
            None if part != BundlePart::Keyboard && store.setting_text(key).is_some() => {
                StoreOperation::RemoveKey { section, key: name }
            }
            _ => continue,
        };
        plan.operations.push(operation);
        plan.operations.extend(older_name_removal(key));
        plan.settings += 1;
    }
}
