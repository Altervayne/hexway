//! The programs Setup installs beside `hexway.exe` when the person ticks
//! their module: each one's token in `install.ini`, its file in the install
//! folder, its name, the Start menu entries it gets, and the folders under
//! `%APPDATA%` and `%LOCALAPPDATA%` that hold its settings. Setup, the
//! record, the shortcuts and the uninstaller all read this one list.

/// The argument that opens Hexspan, the screen ruler, from `hexpick.exe`.
pub const MEASURE_ARGUMENT: &str = "--measure";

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

/// Hexpick, the colour picker, with Hexspan, the screen ruler, as a second
/// entry on the same program.
pub const HEXPICK_PROGRAM: ModuleProgram = ModuleProgram {
    token: "hexpick",
    file: "hexpick.exe",
    name: "Hexpick",
    entries: &[
        ModuleEntry { shortcut: "Hexpick.lnk", arguments: "", icon: 0 },
        ModuleEntry { shortcut: "Hexspan.lnk", arguments: MEASURE_ARGUMENT, icon: 1 },
    ],
    data_folder: "Hexpick",
    settings_schema: 1,
};

/// Every module's program, in the order Setup shows them.
pub const MODULE_PROGRAMS: [ModuleProgram; 1] = [HEXPICK_PROGRAM];

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HEXPICK_PROGRAM, MODULE_PROGRAMS};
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
    fn hexpick_gets_two_start_entries_the_second_opening_hexspan_with_its_own_icon() {
        let hexpick = HEXPICK_PROGRAM;
        assert_eq!(MODULE_PROGRAMS.iter().filter(|module| module.token == "hexpick").count(), 1);
        let entries: Vec<_> = hexpick.entries.iter().map(|entry| (entry.shortcut, entry.arguments, entry.icon)).collect();
        assert_eq!(entries, [("Hexpick.lnk", "", 0), ("Hexspan.lnk", "--measure", 1)]);
        assert_eq!((hexpick.file, hexpick.data_folder), ("hexpick.exe", "Hexpick"));
    }
}
