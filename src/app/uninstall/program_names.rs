//! The names an uninstall removes: the program files, the licence files and
//! the shortcuts the install record lists, after the ones the uninstaller knows
//! itself, Hexway's and each module's, so one the record lost still goes. Each
//! name comes once, whatever its case.

// -- Crate Imports --
use super::steps::{LinkPlace, ProgramNames};
use crate::app::install_folder::{KEPT_RECORD_NAME, PROBE_NAMES};
use crate::config::{HEXWAY_PROGRAM, HEXWAY_SHORTCUT, LICENCE_FILES, MODULE_PROGRAMS, ProgramRecord};

/// The `known` names and every name in `listed` not already among them, in
/// order.
fn with_known<'a>(known: impl IntoIterator<Item = &'a str>, listed: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in known.into_iter().map(str::to_owned).chain(listed) {
        if !names.iter().any(|kept| kept.eq_ignore_ascii_case(&name)) {
            names.push(name);
        }
    }
    names
}

/// The names to remove for the record's `programs`, with the names it
/// `refused`.
pub(super) fn program_names(programs: &[ProgramRecord], refused: Vec<String>) -> ProgramNames {
    let modules = MODULE_PROGRAMS.iter().filter_map(|module| module.file);
    let known_files = std::iter::once(HEXWAY_PROGRAM).chain(modules).chain(LICENCE_FILES);
    let mut files = with_known(known_files, programs.iter().flat_map(|program| program.files.clone()));
    files.extend(PROBE_NAMES.into_iter().chain([KEPT_RECORD_NAME]).map(str::to_owned));
    let entries = MODULE_PROGRAMS.iter().flat_map(|module| module.entries.iter().map(|entry| entry.shortcut));
    let known_entries = std::iter::once(HEXWAY_SHORTCUT).chain(entries);
    let start = with_known(known_entries, programs.iter().flat_map(|program| program.shortcuts.clone()));
    let desktop = with_known([HEXWAY_SHORTCUT], programs.iter().filter_map(|program| program.desktop.clone()));
    let shortcuts = start
        .into_iter()
        .map(|name| (LinkPlace::StartMenu, name))
        .chain(desktop.into_iter().map(|name| (LinkPlace::Desktop, name)))
        .collect();
    ProgramNames { files, shortcuts, refused }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{program_names, with_known};
    use crate::app::uninstall::steps::LinkPlace;
    use crate::config::{LICENCE_FILES, ProgramRecord};

    #[test]
    fn the_known_names_come_first_and_a_listed_name_is_never_repeated() {
        let listed = ["HEXWAY.EXE", "hexway-setup.exe", "hexway-setup.exe", "Hexpick.exe"].map(str::to_owned);
        let known = ["hexway.exe", "hexpick.exe"];
        assert_eq!(with_known(known, listed), ["hexway.exe", "hexpick.exe", "hexway-setup.exe"]);
    }

    #[test]
    fn every_program_and_every_start_entry_go_even_when_the_record_lists_none() {
        let start_menu = |names: &crate::app::uninstall::steps::ProgramNames| -> Vec<String> {
            let start = names.shortcuts.iter().filter(|(place, _)| *place == LinkPlace::StartMenu);
            start.map(|(_, name)| name.clone()).collect()
        };
        let none = program_names(&[], Vec::new());
        assert_eq!(&none.files[..2], ["hexway.exe", "hexpick.exe"]);
        assert_eq!(start_menu(&none), ["Hexway.lnk", "Hexpick.lnk", "Hexsnap.lnk", "Hexspan.lnk"]);
        assert!(none.files.iter().any(|name| name == "hexsnap.exe"), "hexsnap.exe goes too");
        assert!(none.files.iter().any(|name| name == "install.kept.ini"), "a version kept from an update goes too");
        assert!(LICENCE_FILES.iter().all(|file| none.files.iter().any(|name| name == file)), "{:?}", none.files);
        let board = ProgramRecord { token: "hexboard".to_owned(), files: vec!["hexway.exe".to_owned()], ..ProgramRecord::default() };
        let with_board = program_names(&[board], Vec::new());
        assert_eq!((&with_board.files, &with_board.shortcuts), (&none.files, &none.shortcuts), "Hexboard has none");
        let desktop = none.shortcuts.iter().filter(|(place, _)| *place == LinkPlace::Desktop).count();
        assert_eq!(desktop, 1, "a module has no desktop shortcut");
        let renamed = ProgramRecord { shortcuts: vec!["Mine.lnk".to_owned()], ..ProgramRecord::default() };
        assert_eq!(start_menu(&program_names(&[renamed], Vec::new())), ["Hexway.lnk", "Hexpick.lnk", "Hexsnap.lnk", "Hexspan.lnk", "Mine.lnk"]);
    }
}
