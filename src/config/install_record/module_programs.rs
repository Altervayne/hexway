//! The modules Setup adds when the person ticks them: each one's token in
//! `install.ini`, its program's file beside `hexway.exe`, none for a module
//! that is part of Hexway's own program, its name, the Start menu entries it
//! gets, and the folders under `%APPDATA%` and `%LOCALAPPDATA%` that hold its
//! data. Setup, the record, the shortcuts and the uninstaller all read this
//! one list.

// -- Crate Imports --
use super::module_set::Module;

/// One Start menu entry of a module's program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleEntry {
    /// The shortcut's file name, whose stem the Start menu shows.
    pub shortcut: &'static str,
    /// What the shortcut passes the program; empty for nothing.
    pub arguments: &'static str,
    /// The program's own icon the shortcut shows, by its position.
    pub icon: i32,
}

/// A module, and its own program when it has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleProgram {
    pub module: Module,
    /// Its `[program.<token>]` in `install.ini`.
    pub token: &'static str,
    /// Its file, beside `hexway.exe`; none for a module Hexway's own program
    /// holds, whose section names that program.
    pub file: Option<&'static str>,
    pub name: &'static str,
    pub entries: &'static [ModuleEntry],
    /// The folder of its own under `%APPDATA%` and `%LOCALAPPDATA%`.
    pub data_folder: &'static str,
    /// The schema of the `settings.ini` it writes there.
    pub settings_schema: u32,
}

/// Hexpick, the colour picker.
pub const HEXPICK_PROGRAM: ModuleProgram = ModuleProgram {
    module: Module::Hexpick,
    token: "hexpick",
    file: Some("hexpick.exe"),
    name: "Hexpick",
    entries: &[ModuleEntry { shortcut: "Hexpick.lnk", arguments: "", icon: 0 }],
    data_folder: "Hexpick",
    settings_schema: 1,
};

/// Hexsnap, screenshots, screen recordings and text from the screen.
pub const HEXSNAP_PROGRAM: ModuleProgram = ModuleProgram {
    module: Module::Hexsnap,
    token: "hexsnap",
    file: Some("hexsnap.exe"),
    name: "Hexsnap",
    entries: &[ModuleEntry { shortcut: "Hexsnap.lnk", arguments: "", icon: 0 }],
    data_folder: "Hexsnap",
    settings_schema: 1,
};

/// Hexspan, the screen ruler, a program of its own.
pub const HEXSPAN_PROGRAM: ModuleProgram = ModuleProgram {
    module: Module::Hexspan,
    token: "hexspan",
    file: Some("hexspan.exe"),
    name: "Hexspan",
    entries: &[ModuleEntry { shortcut: "Hexspan.lnk", arguments: "", icon: 0 }],
    data_folder: "Hexspan",
    settings_schema: 1,
};

/// Hexboard, the clipboard history, which is part of Hexway's own program:
/// adding it places no file and no entry.
pub const HEXBOARD_PROGRAM: ModuleProgram = ModuleProgram {
    module: Module::Hexboard,
    token: "hexboard",
    file: None,
    name: "Hexboard",
    entries: &[],
    data_folder: "Hexboard",
    settings_schema: 1,
};

/// Every module, in the order Setup shows them.
pub const MODULE_PROGRAMS: [ModuleProgram; 4] = [HEXPICK_PROGRAM, HEXSNAP_PROGRAM, HEXSPAN_PROGRAM, HEXBOARD_PROGRAM];

/// The name of each product's data folders, under `%APPDATA%` and
/// `%LOCALAPPDATA%`: Hexway's, then each module's, which Hexway writes too.
pub fn product_folder_names() -> impl Iterator<Item = &'static str> {
    std::iter::once("Hexway").chain(MODULE_PROGRAMS.iter().map(|module| module.data_folder))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HEXBOARD_PROGRAM, HEXPICK_PROGRAM, HEXSNAP_PROGRAM, HEXSPAN_PROGRAM, MODULE_PROGRAMS};
    use crate::config::HEXBOARD_FILE;
    use crate::config::install_record::{
        HEXWAY_PROGRAM, HEXWAY_SHORTCUT, is_bare_file_name, is_bare_shortcut_name, is_program_token,
    };

    #[test]
    fn every_module_s_names_are_bare_and_none_is_hexway_s() {
        let mut shortcuts = vec![HEXWAY_SHORTCUT];
        let mut files = vec![HEXWAY_PROGRAM];
        for module in MODULE_PROGRAMS {
            assert!(is_program_token(module.token) && module.token != "hexway", "{}", module.token);
            if let Some(file) = module.file {
                assert!(is_bare_file_name(file) && !files.contains(&file), "{file}");
                files.push(file);
            }
            assert!(is_bare_file_name(module.data_folder));
            for entry in module.entries {
                assert!(is_bare_shortcut_name(entry.shortcut) && !shortcuts.contains(&entry.shortcut));
                shortcuts.push(entry.shortcut);
            }
        }
    }

    #[test]
    fn hexpick_hexsnap_and_hexspan_are_programs_of_their_own_each_with_one_entry() {
        let entry = |module: &super::ModuleProgram| -> Vec<_> {
            module.entries.iter().map(|entry| (entry.shortcut, entry.arguments, entry.icon)).collect()
        };
        assert_eq!(entry(&HEXPICK_PROGRAM), [("Hexpick.lnk", "", 0)]);
        assert_eq!(entry(&HEXSNAP_PROGRAM), [("Hexsnap.lnk", "", 0)]);
        assert_eq!(entry(&HEXSPAN_PROGRAM), [("Hexspan.lnk", "", 0)]);
        assert_eq!((HEXSNAP_PROGRAM.file, HEXSNAP_PROGRAM.data_folder), (Some("hexsnap.exe"), "Hexsnap"));
        assert_eq!((HEXPICK_PROGRAM.file, HEXPICK_PROGRAM.data_folder), (Some("hexpick.exe"), "Hexpick"));
        assert_eq!((HEXSPAN_PROGRAM.file, HEXSPAN_PROGRAM.data_folder), (Some("hexspan.exe"), "Hexspan"));
        let tokens: Vec<&str> = MODULE_PROGRAMS.iter().map(|module| module.token).collect();
        assert_eq!(tokens, ["hexpick", "hexsnap", "hexspan", "hexboard"], "the order Setup's rows show");
    }

    #[test]
    fn hexboard_is_a_module_with_no_file_and_no_entry_and_its_data_in_its_own_folders() {
        assert_eq!((HEXBOARD_PROGRAM.file, HEXBOARD_PROGRAM.entries.len()), (None, 0));
        assert_eq!(HEXBOARD_PROGRAM.data_folder, HEXBOARD_FILE.folder, "where Hexboard keeps its settings and store");
    }
}
