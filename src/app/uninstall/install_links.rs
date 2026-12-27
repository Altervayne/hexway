//! What the uninstaller may touch outside the install folder: a shortcut and
//! the Installed apps entry are shared per account, so each goes only when it
//! names this install. A shortcut that names another program, or another copy
//! of Hexway, is the person's; an entry that names another folder belongs to
//! the live install when this one is a stale copy, and one that names nothing
//! is left as it is.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::steps::LinkPlace;
use crate::app::install_folder::{resolved_folder, same_path_text};
use crate::config::HEXWAY_PROGRAM;
use crate::platform::{
    AppsEntrySnapshot, apps_entry_location, apps_entry_uninstall_command, desktop_folder, remove_apps_entry,
    restore_apps_entry, shortcut_target, snapshot_apps_entry, start_menu_programs_folder,
};

/// The folder shortcuts in `place` live in.
pub(super) fn link_folder(place: LinkPlace) -> Option<PathBuf> {
    match place {
        LinkPlace::StartMenu => start_menu_programs_folder(),
        LinkPlace::Desktop => desktop_folder(),
    }
}

/// Whether the shortcut at `link` names one of `programs`: this install's
/// program as resolved, and as this uninstaller was started from it.
pub(super) fn link_names_install(link: &Path, programs: &[PathBuf]) -> bool {
    shortcut_target(link).is_some_and(|target| programs.iter().any(|program| same_path_text(&target, program)))
}

/// Whether an Installed apps entry whose folder reads `location` and whose
/// uninstall command reads `command` is this install's, in `folder`. An
/// entry that names neither, an empty one included, is not: it stays.
pub(super) fn apps_entry_is_ours(location: Option<&str>, command: Option<&str>, folder: &Path) -> bool {
    let located = location
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .is_some_and(|text| same_path_text(Path::new(text), folder));
    let program = command
        .map(command_program)
        .filter(|program| !program.is_empty())
        .is_some_and(|program| same_path_text(Path::new(program), &folder.join(HEXWAY_PROGRAM)));
    located || program
}

/// Remove Hexway's Installed apps entry under `key_path` when it is this
/// install's, in `folder` as resolved or as `own_program` was started from
/// it, and return it as it was. A folder the entry names through a link counts
/// as where it leads. One that cannot be removed whole is put back.
pub(super) fn remove_entry_if_ours(
    folder: &Path,
    own_program: &Path,
    key_path: &str,
) -> Result<Option<AppsEntrySnapshot>, String> {
    let resolved = |text: String| resolved_folder(Path::new(text.trim())).map_or(text, |path| path.display().to_string());
    let location = apps_entry_location(key_path).map(resolved);
    let command = apps_entry_uninstall_command(key_path);
    let started_in = own_program.parent().unwrap_or(folder);
    let ours = apps_entry_is_ours(location.as_deref(), command.as_deref(), folder)
        || apps_entry_is_ours(None, command.as_deref(), started_in);
    if !ours {
        return Ok(None);
    }
    let before = snapshot_apps_entry(key_path).map_err(|error| error.to_string())?;
    if let Err(error) = remove_apps_entry(key_path) {
        let _ = restore_apps_entry(key_path, &before);
        return Err(error.to_string());
    }
    Ok(Some(before))
}

/// The program a command starts, its quotes and arguments taken off.
fn command_program(command: &str) -> &str {
    let command = command.trim();
    match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(rest),
        None => command.split(' ').next().unwrap_or(command),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{apps_entry_is_ours, link_names_install};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::platform::{ComApartment, write_shortcut};
    use std::path::Path;

    #[test]
    fn the_entry_goes_only_when_it_names_this_install() {
        let folder = Path::new(r"D:\Apps\Hexway");
        let command = r#""D:\Apps\Hexway\hexway.exe" --uninstall"#;
        assert!(apps_entry_is_ours(Some(r"d:\apps\hexway"), None, folder), "any case");
        assert!(apps_entry_is_ours(None, Some(command), folder), "by its uninstall command");
        assert!(apps_entry_is_ours(Some(""), Some(command), folder));
        let live = r#""C:\Users\Me\AppData\Local\Programs\Hexway\hexway.exe" --uninstall"#;
        assert!(!apps_entry_is_ours(Some(r"C:\Users\Me\AppData\Local\Programs\Hexway"), Some(live), folder), "a stale copy");
        assert!(!apps_entry_is_ours(None, None, folder), "no entry, or one naming nothing");
        assert!(!apps_entry_is_ours(Some(""), None, folder));
        assert!(!apps_entry_is_ours(Some("  "), Some(r#""""#), folder));
    }

    #[test]
    fn a_shortcut_names_this_install_only_by_its_program() {
        let _apartment = ComApartment::enter_single_threaded();
        let scratch = ScratchFolder::new("install_links");
        let folder = scratch.path.join("Hexway");
        std::fs::create_dir_all(&folder).expect("scratch");
        let ours = scratch.path.join("Ours.lnk");
        let theirs = scratch.path.join("Theirs.lnk");
        write_shortcut(&ours, &folder.join("hexway.exe"), &folder, "Hexway").expect("written");
        write_shortcut(&theirs, &scratch.path.join("other.exe"), &scratch.path, "Other").expect("written");
        let programs = [folder.join("hexway.exe")];
        assert!(link_names_install(&ours, &programs));
        assert!(!link_names_install(&theirs, &programs));
        assert!(!link_names_install(&scratch.path.join("Gone.lnk"), &programs));
    }
}
