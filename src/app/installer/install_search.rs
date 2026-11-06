//! Finding the one install of this account, wherever its folder is. The
//! Installed apps entry, a running Hexway, Start with Windows and the Start
//! menu entry each only say where to look: a place counts when it passes
//! every check a picked folder passes and holds a record naming itself.
//! The default folder comes last, and is the install when it holds one, as
//! the first installs left it. A place whose drive is not there now is
//! remembered, so Setup can say the install cannot be reached instead of
//! installing a second one.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::folder_checks::check_folder;
use super::folder_rules::FolderPlaces;
use crate::config::HEXWAY_SHORTCUT;
use crate::platform::{
    APPS_ENTRY_KEY, DriveKind, SIGN_IN_RUN, apps_entry_location, drive_kind, read_run_value, read_sign_in_task,
    running_hexways, shortcut_target, start_menu_programs_folder,
};

/// What the search found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Found {
    /// The install's folder, resolved, and the hint that named it.
    Install(PathBuf, Hint),
    /// A folder named as the install, on a drive that is not there now.
    Unreachable(PathBuf),
    /// No install: the default folder takes a fresh one.
    Nothing,
}

/// Where a place that may hold the install was named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hint {
    AppsEntry,
    RunningHexway,
    StartWithWindows,
    StartMenu,
    DefaultFolder,
}

/// The places that may hold the install, in the order they are believed.
fn hints() -> Vec<(Hint, PathBuf)> {
    let mut hints: Vec<(Hint, PathBuf)> =
        apps_entry_location(APPS_ENTRY_KEY).map(|location| (Hint::AppsEntry, PathBuf::from(location))).into_iter().collect();
    let running = running_hexways();
    let running = running.iter().filter_map(|hexway| hexway.program()?.parent().map(Path::to_path_buf));
    hints.extend(running.map(|folder| (Hint::RunningHexway, folder)));
    // The sign-in task, then the `Run` value.
    let task = read_sign_in_task().ok().flatten().map(|task| task.command);
    let commands = [task, read_run_value(SIGN_IN_RUN).ok().flatten()];
    let folder = |command: String| Path::new(unquoted(&command)).parent().map(Path::to_path_buf);
    let folders = commands.into_iter().flatten().filter_map(folder);
    hints.extend(folders.map(|folder| (Hint::StartWithWindows, folder)));
    let link = start_menu_programs_folder().and_then(|folder| shortcut_target(&folder.join(HEXWAY_SHORTCUT)));
    hints.extend(link.as_deref().and_then(Path::parent).map(|folder| (Hint::StartMenu, folder.to_path_buf())));
    hints
}

/// A command's program, its quotes taken off.
fn unquoted(command: &str) -> &str {
    let command = command.trim();
    match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(rest),
        None => command,
    }
}

/// Find the install among the hints, then in `default`, against `places`.
pub(super) fn find_install(places: &FolderPlaces, default: &Path) -> Found {
    let mut hints = hints();
    hints.push((Hint::DefaultFolder, default.to_path_buf()));
    weigh(hints, places)
}

/// The first of `hints` that holds the install, else the first on a drive
/// that is not there.
fn weigh(hints: Vec<(Hint, PathBuf)>, places: &FolderPlaces) -> Found {
    let mut unreachable = None;
    for (named_by, hint) in hints {
        let text = hint.to_string_lossy().into_owned();
        match drive_kind(&text) {
            DriveKind::Fixed => {}
            DriveKind::Missing => {
                unreachable.get_or_insert(hint);
                continue;
            }
            DriveKind::Network | DriveKind::Other => continue,
        }
        if let Ok(checked) = check_folder(&hint, places, true)
            && checked.installed
        {
            return Found::Install(checked.folder, named_by);
        }
    }
    unreachable.map_or(Found::Nothing, Found::Unreachable)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Found, Hint, unquoted, weigh};
    use crate::app::install_folder::resolved_folder;
    use crate::app::installer::folder_rules::FolderPlaces;
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use std::path::PathBuf;

    #[test]
    fn a_command_s_program_reads_with_or_without_quotes() {
        assert_eq!(unquoted(r#""D:\Apps\Hexway\hexway.exe""#), r"D:\Apps\Hexway\hexway.exe");
        assert_eq!(unquoted(r#""D:\Apps\Hexway\hexway.exe" --x"#), r"D:\Apps\Hexway\hexway.exe");
        assert_eq!(unquoted(r" D:\hexway.exe "), r"D:\hexway.exe");
    }

    #[test]
    fn only_a_hint_whose_record_names_it_is_the_install() {
        let scratch = ScratchFolder::new("search");
        // Another program's entry naming the folder that holds the install
        // never hides it.
        let base = resolved_folder(&scratch.path);
        let places = FolderPlaces { profile: base.clone(), programs: base.into_iter().collect(), ..FolderPlaces::default() };
        let copy = scratch.path.join("Copy");
        let install = scratch.path.join("Hexway");
        for folder in [&copy, &install] {
            std::fs::create_dir_all(folder).expect("scratch");
        }
        let resolved = resolved_folder(&install).expect("resolved");
        let record = format!("[install]\r\nfolder = {}\r\nversion = 1.0.0\r\n", resolved.display());
        std::fs::write(install.join("install.ini"), &record).expect("record");
        std::fs::write(copy.join("install.ini"), &record).expect("a copy of it");
        let missing = PathBuf::from(r"Q:\Apps\Hexway");
        let hints = vec![(Hint::AppsEntry, copy.clone()), (Hint::RunningHexway, missing.clone()), (Hint::StartMenu, install.clone())];
        assert_eq!(weigh(hints, &places), Found::Install(resolved, Hint::StartMenu), "named by the hint that held it");
        let reachable = if std::path::Path::new(r"Q:\").exists() { Found::Nothing } else { Found::Unreachable(missing.clone()) };
        assert_eq!(weigh(vec![(Hint::AppsEntry, copy), (Hint::StartWithWindows, missing)], &places), reachable);
        let share = vec![(Hint::DefaultFolder, PathBuf::from(r"\\server\share\Hexway"))];
        assert_eq!(weigh(share, &places), Found::Nothing, "never touched");
    }
}
