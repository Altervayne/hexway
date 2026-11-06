//! The side files as the settings window holds them: Hexpick's and
//! Hexspan's, each one side, read once as the app starts, after the ruler's
//! one-time copy, which runs here and nowhere else at startup; and the
//! settings the screen tools read, the picker's from Hexpick's file and the
//! ruler's from Hexspan's. A side module's file joins as one more entry of
//! `SIDES`.

// -- Std Imports --
use std::time::SystemTime;

// -- Crate Imports --
use super::{HexpickSide, SettingsFile};
use crate::app::state::AppState;
use crate::app::state::settings_window::SettingsApp;
use crate::config::{HexpickSettings, RulerCopy, SIDE_FILES, SettingsPaths, SideFile, copy_ruler_once, side_settings_paths};

/// Every side file the settings window edits, in the order of `SIDE_FILES`.
pub(in crate::app::state) const SIDES: [SettingsFile; 2] = [SettingsFile::Hexpick, SettingsFile::Hexspan];

/// The settings window's name for the side `file`.
pub(in crate::app::state) fn settings_file_of(file: SideFile) -> SettingsFile {
    SIDES.iter().zip(SIDE_FILES).find(|(_, side)| *side == file).map_or(SettingsFile::Hexpick, |(file, _)| *file)
}

impl SettingsApp {
    /// The side holding `file`; none for Hexway's own.
    pub(in crate::app::state) fn side(&self, file: SettingsFile) -> Option<&HexpickSide> {
        match file {
            SettingsFile::Hexway => None,
            SettingsFile::Hexpick => Some(&self.hexpick),
            SettingsFile::Hexspan => Some(&self.hexspan),
        }
    }

    pub(in crate::app::state) fn side_mut(&mut self, file: SettingsFile) -> Option<&mut HexpickSide> {
        match file {
            SettingsFile::Hexway => None,
            SettingsFile::Hexpick => Some(&mut self.hexpick),
            SettingsFile::Hexspan => Some(&mut self.hexspan),
        }
    }

    /// Read the side files at `paths`, Hexpick's then Hexspan's, once: the
    /// ruler's keys are first copied into Hexspan's file when it has none
    /// yet, and a copy that fails is owed until it lands.
    pub(in crate::app::state) fn load_sides(&mut self, [hexpick, hexspan]: [Option<SettingsPaths>; 2]) {
        let copied = copy_ruler_once((hexpick.as_ref(), hexspan.as_ref()), SystemTime::now());
        self.hexpick.load_from(hexpick);
        self.hexspan.load_from(hexspan);
        let failed = matches!(copied, RulerCopy::Unreadable(_) | RulerCopy::NotSaved(_));
        self.hexspan.copy_owed = failed.then_some(copied);
    }

    /// The screen tools' settings as the stores hold them now: the picker's
    /// from Hexpick's file, the ruler's from Hexspan's.
    pub(in crate::app::state) fn hexpick_settings(&self) -> HexpickSettings {
        let picker = self.hexpick.settings().picker;
        let ruler = self.hexspan.settings().ruler;
        HexpickSettings { picker, ruler }
    }
}

impl AppState {
    /// Read the side files, once, as the app starts, and open the tools as
    /// they say, before any hotkey registers.
    pub(in crate::app::state) fn load_hexpick_session(&mut self) {
        self.settings_app.load_sides(SIDE_FILES.map(side_settings_paths));
        let settings = self.hexpick_settings();
        self.screen_tool.take_starts(settings);
    }

    /// The screen tools' settings as the stores hold them now.
    pub(in crate::app::state) fn hexpick_settings(&self) -> HexpickSettings {
        self.settings_app.hexpick_settings()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SIDES, settings_file_of};
    use crate::app::state::hexpick_files::SettingsFile;
    use crate::config::{HEXPICK_FILE, HEXSPAN_FILE, SIDE_FILES};

    #[test]
    fn each_side_file_has_its_own_name_in_the_settings_window() {
        assert_eq!(SIDES.len(), SIDE_FILES.len(), "one side per file");
        assert_eq!(settings_file_of(HEXPICK_FILE), SettingsFile::Hexpick);
        assert_eq!(settings_file_of(HEXSPAN_FILE), SettingsFile::Hexspan);
    }
}
