//! The programs Setup installs beside `hexway.exe` when the person ticks
//! their module: each one's token in `install.ini`, its file in the install
//! folder, its name, the Start menu entries it gets, and the folders under
//! `%APPDATA%` and `%LOCALAPPDATA%` that hold its settings. Setup, the
//! record, the shortcuts and the uninstaller all read this one list.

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

/// A module's own program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleProgram {
    /// Its `[program.<token>]` in `install.ini`.
    pub token: &'static str,
    /// Its file, beside `hexway.exe`.
    pub file: &'static str,
    pub name: &'static str,
    pub entries: &'static [ModuleEntry],
    /// The folder of its own under `%APPDATA%` and `%LOCALAPPDATA%`.
    pub data_folder: &'static str,
    /// The schema of the `settings.ini` it writes there.
    pub settings_schema: u32,
}

/// Hexpick, the colour picker.
pub const HEXPICK_PROGRAM: ModuleProgram = ModuleProgram {
    token: "hexpick",
    file: "hexpick.exe",
    name: "Hexpick",
    entries: &[ModuleEntry { shortcut: "Hexpick.lnk", arguments: "", icon: 0 }],
    data_folder: "Hexpick",
    settings_schema: 1,
};

/// Hexsnap, screenshots, screen recordings and text from the screen.
pub const HEXSNAP_PROGRAM: ModuleProgram = ModuleProgram {
    token: "hexsnap",
    file: "hexsnap.exe",
    name: "Hexsnap",
    entries: &[ModuleEntry { shortcut: "Hexsnap.lnk", arguments: "", icon: 0 }],
    data_folder: "Hexsnap",
    settings_schema: 1,
};

/// Hexspan, the screen ruler, a program of its own.
pub const HEXSPAN_PROGRAM: ModuleProgram = ModuleProgram {
    token: "hexspan",
    file: "hexspan.exe",
    name: "Hexspan",
    entries: &[ModuleEntry { shortcut: "Hexspan.lnk", arguments: "", icon: 0 }],
    data_folder: "Hexspan",
    settings_schema: 1,
};

/// Every module's program, in the order Setup shows them.
pub const MODULE_PROGRAMS: [ModuleProgram; 3] = [HEXPICK_PROGRAM, HEXSNAP_PROGRAM, HEXSPAN_PROGRAM];

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HEXPICK_PROGRAM, HEXSNAP_PROGRAM, HEXSPAN_PROGRAM, MODULE_PROGRAMS};
    use crate::config::install_record::{
        HEXWAY_PROGRAM, HEXWAY_SHORTCUT, is_bare_file_name, is_bare_shortcut_name, is_program_token,
    };

    #[test]
    fn every_module_s_names_are_bare_and_none_is_hexway_s() {
        let mut shortcuts = vec![HEXWAY_SHORTCUT];
        let mut files = vec![HEXWAY_PROGRAM];
        for module in MODULE_PROGRAMS {
            assert!(is_program_token(module.token) && module.token != "hexway", "{}", module.token);
            assert!(is_bare_file_name(module.file) && !files.contains(&module.file), "{}", module.file);
            files.push(module.file);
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
        assert_eq!((HEXSNAP_PROGRAM.file, HEXSNAP_PROGRAM.data_folder), ("hexsnap.exe", "Hexsnap"));
        assert_eq!((HEXPICK_PROGRAM.file, HEXPICK_PROGRAM.data_folder), ("hexpick.exe", "Hexpick"));
        assert_eq!((HEXSPAN_PROGRAM.file, HEXSPAN_PROGRAM.data_folder), ("hexspan.exe", "Hexspan"));
        let tokens: Vec<&str> = MODULE_PROGRAMS.iter().map(|module| module.token).collect();
        assert_eq!(tokens, ["hexpick", "hexsnap", "hexspan"], "the order Setup's rows show");
    }
}
