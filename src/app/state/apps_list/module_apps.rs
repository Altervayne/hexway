//! Which installed apps are a module's own program: the shortcut points at
//! `hexpick.exe`, `hexsnap.exe` or `hexspan.exe` in the folder the running
//! program lives in. Start draws their logo in place of the shell's icon.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

// -- Crate Imports --
use crate::config::{MODULE_PROGRAMS, expand_environment_variables};
use crate::ui::ModuleLogo;

/// The folder the running program lives in, when it is known.
pub(in crate::app::state) fn own_folder() -> Option<&'static Path> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| std::env::current_exe().ok()?.parent().map(Path::to_path_buf))
        .as_deref()
}

/// The module whose program `link_target` names, when the file is one of the
/// module programs in `own_folder`: a shortcut's `%VAR%` expanded, the folder
/// and the file name compared without regard to case.
pub(in crate::app::state) fn module_of(link_target: &str, own_folder: &Path) -> Option<ModuleLogo> {
    let expanded = expand_environment_variables(link_target.trim());
    let path = Path::new(&expanded);
    let file = path.file_name()?.to_str()?;
    if folded(path.parent()?) != folded(own_folder) {
        return None;
    }
    let module = MODULE_PROGRAMS.iter().find(|module| module.file.is_some_and(|own| own.eq_ignore_ascii_case(file)))?;
    match module.token {
        "hexpick" => Some(ModuleLogo::Hexpick),
        "hexsnap" => Some(ModuleLogo::Hexsnap),
        "hexspan" => Some(ModuleLogo::Hexspan),
        _ => None,
    }
}

/// A folder as compared: lower case, backslashes, no trailing separator.
fn folded(folder: &Path) -> String {
    let text = folder.to_string_lossy().replace('/', "\\").to_lowercase();
    text.trim_end_matches('\\').to_owned()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::module_of;
    use crate::ui::ModuleLogo;
    use std::path::Path;

    const FOLDER: &str = r"C:\Tools\Hexway";

    #[test]
    fn only_a_module_program_in_the_own_folder_is_marked() {
        let own = Path::new(FOLDER);
        assert_eq!(module_of(r"C:\Tools\Hexway\hexsnap.exe", own), Some(ModuleLogo::Hexsnap));
        assert_eq!(module_of(r"C:\Tools\Hexway\hexpick.exe", own), Some(ModuleLogo::Hexpick));
        assert_eq!(module_of(r"C:\Tools\Hexway\hexspan.exe", own), Some(ModuleLogo::Hexspan));
        assert_eq!(module_of(r"C:\Tools\Hexway\hexway.exe", own), None, "Hexway itself keeps its icon");
        assert_eq!(module_of(r"C:\Tools\Hexway\other.exe", own), None);
    }

    #[test]
    fn the_folder_and_the_file_match_without_regard_to_case_or_the_slash() {
        let own = Path::new(FOLDER);
        assert_eq!(module_of(r"c:\tools\HEXWAY\HexSnap.EXE", own), Some(ModuleLogo::Hexsnap));
        assert_eq!(module_of("C:/Tools/Hexway/hexpick.exe", own), Some(ModuleLogo::Hexpick));
        assert_eq!(module_of(r"C:\Tools\Hexway\hexspan.exe", Path::new(r"C:\Tools\Hexway\")), Some(ModuleLogo::Hexspan));
    }

    #[test]
    fn a_module_program_elsewhere_is_not_marked() {
        let own = Path::new(FOLDER);
        assert_eq!(module_of(r"D:\Other\hexsnap.exe", own), None, "another folder");
        assert_eq!(module_of(r"C:\Tools\Hexway\sub\hexsnap.exe", own), None, "a sub-folder");
        assert_eq!(module_of(r"C:\Tools\HexwayOld\hexpick.exe", own), None, "a folder that only starts the same");
        assert_eq!(module_of("hexsnap.exe", own), None, "no folder");
    }
}
