//! Who holds a hotkey, across both settings files. Start's, the hives', the
//! put-back, Quiet mode's, the tray's and the routines' chords live in
//! `settings.ini`; Hexpick's pick and measure chords live in its own file. A
//! chord recorded for one is checked against all of them, so a clash names
//! its owner wherever it is kept, and a chord is only ever moved between two
//! hotkeys of one file: one step touches one file.

// -- Crate Imports --
use super::SettingsFile;
use crate::app::state::AppState;
use crate::app::state::hive_words::SUGGESTED_NAME;
use crate::config::{HotkeyChord, HotkeySetting, SettingKey, StoreOperation};
use crate::ui::HotkeyTarget;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

/// The file whose key `target` is.
pub(in crate::app::state) fn file_of(target: &HotkeyTarget) -> SettingsFile {
    match target {
        HotkeyTarget::Measure | HotkeyTarget::Pick => SettingsFile::Hexpick,
        _ => SettingsFile::Hexway,
    }
}

impl AppState {
    /// The chord `target` holds now.
    pub(in crate::app::state) fn hotkey_of(&self, target: &HotkeyTarget) -> HotkeySetting {
        match target {
            HotkeyTarget::Start => self.settings.effective.start_hotkey,
            HotkeyTarget::PutBack => self.settings.effective.hives.put_back_hotkey,
            HotkeyTarget::Quiet => self.settings.effective.quiet.hotkey,
            HotkeyTarget::Tray => self.settings.effective.tray.hotkey,
            HotkeyTarget::Measure => self.hexpick_settings().ruler.hotkey,
            HotkeyTarget::Pick => self.hexpick_settings().picker.hotkey,
            HotkeyTarget::Hive(id) => self
                .hive_named(id)
                .map_or(HotkeySetting::Off, |hive| hive.hotkey),
            HotkeyTarget::Routine(id) => self
                .settings
                .session
                .store()
                .start()
                .routines()
                .iter()
                .find(|routine| routine.id == *id)
                .map_or(HotkeySetting::Off, |routine| routine.hotkey),
        }
    }

    /// Which of Hexway's hotkeys holds `chord`, if one does.
    pub(in crate::app::state) fn owner_of(&self, chord: HotkeyChord) -> Option<HotkeyTarget> {
        let held = HotkeySetting::Chord(chord);
        let fixed = [HotkeyTarget::Start, HotkeyTarget::PutBack, HotkeyTarget::Quiet, HotkeyTarget::Tray];
        let tools = [HotkeyTarget::Measure, HotkeyTarget::Pick];
        if let Some(owner) = fixed.into_iter().chain(tools).find(|owner| self.hotkey_of(owner) == held) {
            return Some(owner);
        }
        let store = self.settings.session.store();
        let hive = store
            .hives()
            .iter()
            .find(|hive| hive.hotkey == held)
            .map(|hive| HotkeyTarget::Hive(hive.id.clone()));
        hive.or_else(|| {
            store
                .start()
                .routines()
                .iter()
                .find(|routine| routine.hotkey == held)
                .map(|routine| HotkeyTarget::Routine(routine.id.clone()))
        })
    }

    /// Whether `config.ini` sets `target`'s hotkey.
    pub(in crate::app::state) fn hotkey_locked(&self, target: &HotkeyTarget) -> bool {
        match target {
            HotkeyTarget::Start => self.settings.effective.is_locked(SettingKey::StartHotkey),
            HotkeyTarget::PutBack => self
                .settings
                .effective
                .is_locked(SettingKey::HivePutBackHotkey),
            HotkeyTarget::Quiet => self.settings.effective.is_locked(SettingKey::QuietHotkey),
            HotkeyTarget::Tray => self.settings.effective.is_locked(SettingKey::TrayHotkey),
            HotkeyTarget::Hive(_) | HotkeyTarget::Routine(_) | HotkeyTarget::Measure | HotkeyTarget::Pick => false,
        }
    }

    /// A hive's name, for a sentence's `{hive}`; empty for Hexway's own
    /// hotkeys, whose sentences name them in their own words.
    pub(in crate::app::state) fn hive_name(&self, target: &HotkeyTarget) -> String {
        match target {
            HotkeyTarget::Hive(id) => self.hive_named(id).map_or_else(
                || format!("hive.{id}"),
                |hive| hive.name_or(self.catalog().text(SUGGESTED_NAME)).to_owned(),
            ),
            HotkeyTarget::Routine(id) => self.routine_name_of(id),
            _ => String::new(),
        }
    }

    /// `phrase` with `{hotkey}` naming `target`: its row's label, or the
    /// hive's name.
    pub(in crate::app::state) fn with_hotkey_name(&self, phrase: Phrase, target: &HotkeyTarget) -> Phrase {
        match target {
            HotkeyTarget::Start => phrase.with_copy("hotkey", copy::START_HOTKEY_STEP),
            HotkeyTarget::PutBack => phrase.with_copy("hotkey", copy::PUT_BACK_STEP),
            HotkeyTarget::Quiet => phrase.with_copy("hotkey", copy::QUIET_HOTKEY_STEP),
            HotkeyTarget::Tray => phrase.with_copy("hotkey", copy::TRAY_HOTKEY_STEP),
            HotkeyTarget::Measure => phrase.with_copy("hotkey", copy::MEASURE_HOTKEY_STEP),
            HotkeyTarget::Pick => phrase.with_copy("hotkey", copy::PICK_HOTKEY_STEP),
            HotkeyTarget::Hive(_) | HotkeyTarget::Routine(_) => {
                phrase.with("hotkey", self.hive_name(target))
            }
        }
    }

    /// The step giving `target` the chord `chord`.
    pub(in crate::app::state) fn hotkey_step(&self, target: &HotkeyTarget, chord: HotkeyChord) -> Phrase {
        let step = Phrase::new(copy::STEP_HOTKEY_SET).with_chord("chord", chord);
        self.with_hotkey_name(step, target)
    }

    /// Commit a hotkey change to the file `target`'s key is in.
    pub(in crate::app::state) fn commit_hotkey_change(
        &mut self,
        target: &HotkeyTarget,
        label: Phrase,
        operations: Vec<StoreOperation>,
    ) {
        match file_of(target) {
            SettingsFile::Hexway => {
                self.commit_settings_change(label, operations, None, None);
            }
            SettingsFile::Hexpick => {
                self.commit_hexpick_change(label, operations, None);
            }
        }
    }

    /// Whether the hotkey `target` and the one `owner` holds can trade a
    /// chord as one step: both are in the same file.
    pub(in crate::app::state) fn can_move_chord(&self, owner: &HotkeyTarget, target: &HotkeyTarget) -> bool {
        chord_can_move(self.hotkey_locked(owner), owner, target)
    }
}

/// Whether a chord held by `owner` (`locked` when `config.ini` sets it) can
/// move to `target` as one step: the two are kept in one file.
fn chord_can_move(locked: bool, owner: &HotkeyTarget, target: &HotkeyTarget) -> bool {
    !locked && file_of(owner) == file_of(target)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{chord_can_move, file_of};
    use crate::app::state::hexpick_files::SettingsFile;
    use crate::ui::HotkeyTarget;

    #[test]
    fn a_chord_moves_only_between_hotkeys_of_one_file_and_never_out_of_a_locked_one() {
        assert_eq!(file_of(&HotkeyTarget::Pick), SettingsFile::Hexpick);
        assert_eq!(file_of(&HotkeyTarget::Start), SettingsFile::Hexway);
        assert!(chord_can_move(false, &HotkeyTarget::Measure, &HotkeyTarget::Pick), "both Hexpick's");
        assert!(chord_can_move(false, &HotkeyTarget::Start, &HotkeyTarget::PutBack), "both Hexway's");
        assert!(!chord_can_move(false, &HotkeyTarget::Start, &HotkeyTarget::Pick), "across the files: named, not moved");
        assert!(!chord_can_move(false, &HotkeyTarget::Pick, &HotkeyTarget::Hive("a".to_owned())));
        assert!(!chord_can_move(true, &HotkeyTarget::Start, &HotkeyTarget::PutBack), "config.ini sets it");
    }
}
