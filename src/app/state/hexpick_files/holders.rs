//! Who holds a hotkey, across the settings files. Start's, the hives', the
//! put-back, Quiet mode's, the tray's, the history's, the quick ring's and the
//! routines' chords live in `settings.ini`; Hexpick's pick chord lives in its own file, Hexspan's
//! measure chord in its own, and Hexsnap's and Hexboard's each in its own. A chord recorded for
//! one is checked against all of them, so a clash names its owner wherever
//! it is kept, and a chord is only ever moved between two hotkeys of one
//! file: one step touches one file.

// -- Crate Imports --
use super::SettingsFile;
use crate::app::state::AppState;
use crate::app::state::hive_words::SUGGESTED_NAME;
use crate::app::state::shortcut_registry::{Gate, holder_of};
use crate::config::{HotkeyChord, HotkeySetting, SettingKey, StoreOperation};
use crate::ui::HotkeyTarget;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

/// The file whose key `target` is.
pub(in crate::app::state) fn file_of(target: &HotkeyTarget) -> SettingsFile {
    match target {
        HotkeyTarget::Pick => SettingsFile::Hexpick,
        HotkeyTarget::Measure => SettingsFile::Hexspan,
        HotkeyTarget::Snap => SettingsFile::Hexsnap,
        HotkeyTarget::Clipboard => SettingsFile::Hexboard,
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
            HotkeyTarget::DockStep => self.settings.effective.dock.step_hotkey,
            HotkeyTarget::History => self.settings.effective.history.hotkey,
            HotkeyTarget::QuickRing => self.settings.effective.ring.hotkey,
            HotkeyTarget::Measure => self.hexpick_settings().ruler.hotkey,
            HotkeyTarget::Pick => self.hexpick_settings().picker.hotkey,
            HotkeyTarget::Snap => self.screen_tool.snap_hotkey().map_or(HotkeySetting::Off, HotkeySetting::Chord),
            HotkeyTarget::Clipboard => self.settings_app.hexboard.board_settings().hotkey,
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

    /// Which of Hexway's hotkeys holds `chord`, if one does: registered or
    /// held back by its gate, a bound chord counts.
    pub(in crate::app::state) fn owner_of(&self, chord: HotkeyChord) -> Option<HotkeyTarget> {
        holder_of(&self.shortcut_sources(), chord, Gate::Bound)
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
            HotkeyTarget::DockStep => self.settings.effective.is_locked(SettingKey::StepHotkey),
            HotkeyTarget::History => self.settings.effective.is_locked(SettingKey::HistoryHotkey),
            HotkeyTarget::QuickRing => self.settings.effective.is_locked(SettingKey::RingHotkey),
            HotkeyTarget::Hive(_)
            | HotkeyTarget::Routine(_)
            | HotkeyTarget::Measure
            | HotkeyTarget::Pick
            | HotkeyTarget::Snap
            | HotkeyTarget::Clipboard => false,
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
            HotkeyTarget::DockStep => phrase.with_copy("hotkey", copy::STEP_HOTKEY_STEP),
            HotkeyTarget::History => phrase.with_copy("hotkey", copy::HISTORY_HOTKEY_STEP),
            HotkeyTarget::QuickRing => phrase.with_copy("hotkey", copy::RING_HOTKEY_STEP),
            HotkeyTarget::Measure => phrase.with_copy("hotkey", copy::MEASURE_HOTKEY_STEP),
            HotkeyTarget::Pick => phrase.with_copy("hotkey", copy::PICK_HOTKEY_STEP),
            HotkeyTarget::Snap => phrase.with_copy("hotkey", copy::SNAP_HOTKEY_STEP),
            HotkeyTarget::Clipboard => phrase.with_copy("hotkey", copy::BOARD_HOTKEY_STEP),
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
            // Routed by its key: the picker's to Hexpick's file, the ruler's to
            // Hexspan's, the capture's to Hexsnap's.
            SettingsFile::Hexpick | SettingsFile::Hexspan | SettingsFile::Hexsnap | SettingsFile::Hexboard => {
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
        assert_eq!(file_of(&HotkeyTarget::Measure), SettingsFile::Hexspan, "the ruler's key is in Hexspan's file");
        assert_eq!(file_of(&HotkeyTarget::Start), SettingsFile::Hexway);
        assert_eq!(file_of(&HotkeyTarget::Snap), SettingsFile::Hexsnap, "Hexsnap's key is in its own file");
        assert_eq!(file_of(&HotkeyTarget::Clipboard), SettingsFile::Hexboard, "and Hexboard's in its own");
        assert!(!chord_can_move(false, &HotkeyTarget::Clipboard, &HotkeyTarget::Snap), "two files: named, not moved");
        assert!(chord_can_move(false, &HotkeyTarget::Snap, &HotkeyTarget::Snap));
        assert!(!chord_can_move(false, &HotkeyTarget::Snap, &HotkeyTarget::Start), "two files: named, not moved");
        assert!(!chord_can_move(false, &HotkeyTarget::Snap, &HotkeyTarget::Pick));
        assert!(!chord_can_move(false, &HotkeyTarget::Measure, &HotkeyTarget::Pick), "two files now: named, not moved");
        assert!(chord_can_move(false, &HotkeyTarget::Measure, &HotkeyTarget::Measure));
        assert!(chord_can_move(false, &HotkeyTarget::Start, &HotkeyTarget::PutBack), "both Hexway's");
        assert!(!chord_can_move(false, &HotkeyTarget::Start, &HotkeyTarget::Pick), "across the files: named, not moved");
        assert!(!chord_can_move(false, &HotkeyTarget::Pick, &HotkeyTarget::Hive("a".to_owned())));
        assert!(!chord_can_move(true, &HotkeyTarget::Start, &HotkeyTarget::PutBack), "config.ini sets it");
    }
}
