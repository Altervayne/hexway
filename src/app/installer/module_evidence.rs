//! Whether a module left files of its own on this PC: its settings, its state
//! or its history. Only that a file is there is asked; none is opened. A
//! module used before Setup asked about modules is known by them. Hexboard
//! never is: it records, so nothing but the person's own choice adds it.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use crate::config::module_history::{HistoryModule, store_path};
use crate::config::{
    HEXPICK_FILE, HEXSNAP_FILE, HEXSPAN_FILE, Module, SideFile, hexpick_history_path, hexsnap_state_path,
    side_settings_paths,
};

/// Whether `module` left a file of its own on this PC.
pub(super) fn used_here(module: Module) -> bool {
    any_is_there(files_of(module))
}

fn any_is_there(files: Vec<Option<PathBuf>>) -> bool {
    files.into_iter().flatten().any(|file| file.is_file())
}

/// The files that say `module` was used.
fn files_of(module: Module) -> Vec<Option<PathBuf>> {
    let settings = |file: SideFile| side_settings_paths(file).map(|paths| paths.settings_file);
    let history = |module: HistoryModule| module.folder().map(|folder| store_path(&folder));
    match module {
        Module::Hexpick => vec![settings(HEXPICK_FILE), hexpick_history_path()],
        Module::Hexsnap => vec![settings(HEXSNAP_FILE), hexsnap_state_path(), history(HistoryModule::Hexsnap)],
        Module::Hexspan => vec![settings(HEXSPAN_FILE), history(HistoryModule::Hexspan)],
        Module::Hexboard => Vec::new(),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{any_is_there, files_of};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::config::{MODULE_PROGRAMS, Module};
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn a_file_that_is_there_counts_whatever_it_holds_and_is_never_opened() {
        let scratch = ScratchFolder::new("module_evidence");
        let file = scratch.path.join("settings.ini");
        assert!(!any_is_there(vec![Some(file.clone()), None]));
        std::fs::write(&file, b"\xff\x00 no settings at all").expect("scratch");
        // Held unshared, so any read of it would fail.
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&file).expect("held");
        assert!(std::fs::read(&file).is_err());
        assert!(any_is_there(vec![None, Some(file)]));
        drop(held);
        assert!(!any_is_there(vec![Some(scratch.path.clone())]), "a folder is no file of a module");
    }

    #[test]
    fn each_module_s_files_sit_in_its_own_folders_and_hexboard_names_none() {
        // The paths are resolved only; nothing on this PC is looked at.
        for module in MODULE_PROGRAMS {
            let files = files_of(module.module);
            assert_eq!(files.is_empty(), module.module == Module::Hexboard, "{}", module.name);
            for file in files.into_iter().flatten() {
                assert!(file.components().any(|part| part.as_os_str() == module.data_folder), "{}", file.display());
            }
        }
    }
}
