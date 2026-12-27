//! The side files as the settings window holds them: Hexpick's, Hexspan's,
//! Hexsnap's and Hexboard's, each one side, read once as the app starts, after the
//! ruler's one-time copy, which runs here and nowhere else at startup; and the
//! settings the screen tools read, the picker's from Hexpick's file, the
//! ruler's from Hexspan's and the capture's from Hexsnap's. A side module's
//! file joins as one more entry of `SIDES`.

// -- Std Imports --
use std::time::SystemTime;

// -- Crate Imports --
use super::{HexpickSide, SettingsFile};
use crate::app::state::AppState;
use crate::app::quit_bound::StopBudget;
use crate::app::state::settings_window::SettingsApp;
use crate::config::{
    HexpickSettings, HexsnapSettings, RulerCopy, SIDE_FILES, SettingsPaths, SideFile, copy_ruler_once, side_settings_paths,
};
use crate::locale::TextKey;
use crate::ui::settings_copy as copy;

/// Every side file the settings window edits, in the order of `SIDE_FILES`.
pub(in crate::app::state) const SIDES: [SettingsFile; 4] =
    [SettingsFile::Hexpick, SettingsFile::Hexspan, SettingsFile::Hexsnap, SettingsFile::Hexboard];

/// The settings window's name for the side `file`.
pub(in crate::app::state) fn settings_file_of(file: SideFile) -> SettingsFile {
    SIDES.iter().zip(SIDE_FILES).find(|(_, side)| *side == file).map_or(SettingsFile::Hexpick, |(file, _)| *file)
}

/// What the status line says when a change to the side `file` could not be
/// saved, naming its program.
pub(in crate::app::state) fn not_saved_words(file: SettingsFile) -> TextKey {
    match file {
        SettingsFile::Hexspan => copy::HEXSPAN_NOT_SAVED,
        SettingsFile::Hexsnap => copy::HEXSNAP_NOT_SAVED,
        SettingsFile::Hexboard => copy::HEXBOARD_NOT_SAVED,
        SettingsFile::Hexway | SettingsFile::Hexpick => copy::SCREEN_TOOLS_NOT_SAVED,
    }
}

/// What the status line says when a change to the side `file` is not saved
/// because the line that names its module is gone from it.
pub(in crate::app::state) fn lost_header_words(file: SettingsFile) -> TextKey {
    match file {
        SettingsFile::Hexspan => copy::HEXSPAN_LOST_HEADER,
        SettingsFile::Hexsnap => copy::HEXSNAP_LOST_HEADER,
        SettingsFile::Hexboard => copy::HEXBOARD_LOST_HEADER,
        SettingsFile::Hexway | SettingsFile::Hexpick => copy::SCREEN_TOOLS_LOST_HEADER,
    }
}

/// What the status line says when another program kept the side `file`
/// busy, naming its program.
pub(in crate::app::state) fn in_use_words(file: SettingsFile) -> TextKey {
    match file {
        SettingsFile::Hexspan => copy::HEXSPAN_IN_USE,
        SettingsFile::Hexsnap => copy::HEXSNAP_IN_USE,
        SettingsFile::Hexboard => copy::HEXBOARD_IN_USE,
        SettingsFile::Hexway | SettingsFile::Hexpick => copy::SCREEN_TOOLS_IN_USE,
    }
}

/// What the status line says when the side `file` on disk cannot be read,
/// naming its program.
pub(in crate::app::state) fn unreadable_words(file: SettingsFile) -> TextKey {
    match file {
        SettingsFile::Hexspan => copy::HEXSPAN_UNREADABLE,
        SettingsFile::Hexsnap => copy::HEXSNAP_UNREADABLE,
        SettingsFile::Hexboard => copy::HEXBOARD_UNREADABLE,
        SettingsFile::Hexway | SettingsFile::Hexpick => copy::SCREEN_TOOLS_UNREADABLE,
    }
}

impl SettingsApp {
    /// The side holding `file`; none for Hexway's own.
    pub(in crate::app::state) fn side(&self, file: SettingsFile) -> Option<&HexpickSide> {
        match file {
            SettingsFile::Hexway => None,
            SettingsFile::Hexpick => Some(&self.hexpick),
            SettingsFile::Hexspan => Some(&self.hexspan),
            SettingsFile::Hexsnap => Some(&self.hexsnap),
            SettingsFile::Hexboard => Some(&self.hexboard),
        }
    }

    pub(in crate::app::state) fn side_mut(&mut self, file: SettingsFile) -> Option<&mut HexpickSide> {
        match file {
            SettingsFile::Hexway => None,
            SettingsFile::Hexpick => Some(&mut self.hexpick),
            SettingsFile::Hexspan => Some(&mut self.hexspan),
            SettingsFile::Hexsnap => Some(&mut self.hexsnap),
            SettingsFile::Hexboard => Some(&mut self.hexboard),
        }
    }

    /// Read the side files at `paths`, in the order of `SIDE_FILES`,
    /// once: the ruler's keys are first copied into Hexspan's file when it has
    /// none yet, and a copy that fails is owed until it lands.
    pub(in crate::app::state) fn load_sides(&mut self, [hexpick, hexspan, hexsnap, hexboard]: [Option<SettingsPaths>; 4]) {
        let copied = copy_ruler_once((hexpick.as_ref(), hexspan.as_ref()), SystemTime::now());
        self.hexpick.load_from(hexpick);
        self.hexspan.load_from(hexspan);
        self.hexsnap.load_from(hexsnap);
        self.hexboard.load_from(hexboard);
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

    /// Hexsnap's settings as its store holds them now.
    pub(in crate::app::state) fn hexsnap_settings(&self) -> HexsnapSettings {
        self.hexsnap.snap_settings()
    }

    /// Tell every side file's writer to save what it holds and stop.
    pub(in crate::app::state) fn signal_side_writers(&self) {
        [&self.hexpick, &self.hexspan, &self.hexsnap, &self.hexboard].into_iter().for_each(HexpickSide::signal_writer_stop);
    }

    /// Wait for every side file's writer against `budget`.
    pub(in crate::app::state) fn finish_side_writers(&mut self, budget: &mut StopBudget) {
        for side in [&mut self.hexpick, &mut self.hexspan, &mut self.hexsnap, &mut self.hexboard] {
            side.finish_writer(budget);
        }
    }
}

impl AppState {
    /// Read the side files, once, as the app starts, and open the tools as
    /// they say, before any hotkey registers.
    pub(in crate::app::state) fn load_hexpick_session(&mut self) {
        self.settings_app.load_sides(SIDE_FILES.map(side_settings_paths));
        let (settings, snap) = (self.hexpick_settings(), self.settings_app.hexsnap_settings());
        self.screen_tool.take_starts(settings, &snap);
    }

    /// The screen tools' settings as the stores hold them now.
    pub(in crate::app::state) fn hexpick_settings(&self) -> HexpickSettings {
        self.settings_app.hexpick_settings()
    }

    /// Hexsnap's file read again, so a hand edit made since is taken in, and
    /// its settings as the store holds them now.
    pub(in crate::app::state) fn live_hexsnap_settings(&mut self) -> HexsnapSettings {
        self.refresh_side_from_disk(SettingsFile::Hexsnap);
        self.settings_app.hexsnap_settings()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SIDES, in_use_words, lost_header_words, not_saved_words, settings_file_of, unreadable_words};
    use crate::app::state::hexpick_files::SettingsFile;
    use crate::config::{HEXBOARD_FILE, HEXPICK_FILE, HEXSNAP_FILE, HEXSPAN_FILE, SIDE_FILES};
    use crate::locale::Catalog;

    #[test]
    fn each_side_file_has_its_own_name_in_the_settings_window() {
        assert_eq!(SIDES.len(), SIDE_FILES.len(), "one side per file");
        assert_eq!(settings_file_of(HEXPICK_FILE), SettingsFile::Hexpick);
        assert_eq!(settings_file_of(HEXSPAN_FILE), SettingsFile::Hexspan);
        assert_eq!(settings_file_of(HEXSNAP_FILE), SettingsFile::Hexsnap);
        assert_eq!(settings_file_of(HEXBOARD_FILE), SettingsFile::Hexboard);
    }

    #[test]
    fn a_side_file_that_fails_is_named_on_the_status_line() {
        let english = Catalog::english();
        let programs = [
            (SettingsFile::Hexpick, "Hexpick", ["Hexspan", "Hexsnap", "Hexboard"]),
            (SettingsFile::Hexspan, "Hexspan", ["Hexpick", "Hexsnap", "Hexboard"]),
            (SettingsFile::Hexsnap, "Hexsnap", ["Hexpick", "Hexspan", "Hexboard"]),
            (SettingsFile::Hexboard, "Hexboard", ["Hexpick", "Hexspan", "Hexsnap"]),
        ];
        for (file, program, others) in programs {
            for words in [english.text(not_saved_words(file)), english.text(unreadable_words(file))] {
                assert!(words.starts_with(&format!("{program}'s settings")) && others.iter().all(|other| !words.contains(other)), "{words}");
            }
            let lost = english.text(lost_header_words(file));
            let header = SIDES.iter().zip(SIDE_FILES).find(|(side, _)| **side == file).expect("a side").1.header;
            assert!(lost.starts_with(&format!("{program}'s file")) && lost.contains(&format!("[{header}]")), "{lost}");
            let in_use = english.text(in_use_words(file));
            assert!(in_use.contains(&format!("{program}'s settings")) && others.iter().all(|other| !in_use.contains(other)), "{in_use}");
        }
    }
}
