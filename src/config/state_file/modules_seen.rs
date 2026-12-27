//! `[modules]` in `state.ini`: `added`, the modules added at the last start,
//! by the token the install record gives each (`hexpick, hexsnap`), or
//! `none`. The next start tells from it which modules came since. Without
//! the section nothing is known, so nothing counts as come. A token this
//! build does not know adds nothing.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::super::ini::IniDocument;
use super::super::install_record::{MODULE_PROGRAMS, ModuleSet};
use super::super::settings::StoreOperation;

pub(super) const SECTION_MODULES: &str = "modules";
const KEY_ADDED: &str = "added";
const NO_MODULE: &str = "none";

/// The modules `[modules]` lists; `None` without the section or its key.
pub(super) fn from_document(document: &IniDocument) -> Option<ModuleSet> {
    let added = document.section(SECTION_MODULES)?.entry(KEY_ADDED)?;
    let named = |token: &str| MODULE_PROGRAMS.iter().find(|program| program.token.eq_ignore_ascii_case(token.trim()));
    Some(added.value.split(',').filter_map(named).fold(ModuleSet::NONE, |set, program| set.with(program.module)))
}

/// Write `added` as `[modules]` into the `state.ini` at `path`, keeping every
/// other line.
pub fn save_modules_seen(path: &Path, added: ModuleSet) -> Result<(), String> {
    let tokens: Vec<&str> = MODULE_PROGRAMS.iter().filter(|program| added.has(program.module)).map(|program| program.token).collect();
    let value = if tokens.is_empty() { NO_MODULE.to_owned() } else { tokens.join(", ") };
    super::save_state_operations(
        path,
        &[StoreOperation::SetKey { section: SECTION_MODULES.to_owned(), key: KEY_ADDED.to_owned(), value }],
    )
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::save_modules_seen;
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{Module, ModuleSet, load_state};

    #[test]
    fn the_modules_are_written_and_read_back_keeping_the_other_sections() {
        let folder = ScratchDirectory::new("modules_seen");
        let path = folder.write("state.ini", b"[notices]\r\nnew_screen = shown\r\n");
        assert_eq!(load_state(Some(&path)).modules_seen, None, "no start kept them yet");
        for added in [ModuleSet::NONE, ModuleSet::NONE.with(Module::Hexpick).with(Module::Hexboard), ModuleSet::ALL] {
            save_modules_seen(&path, added).expect("saved");
            let state = load_state(Some(&path));
            assert_eq!(state.modules_seen, Some(added));
            assert!(state.dismissed("new_screen"), "the other sections stay");
        }
    }

    #[test]
    fn a_module_this_build_does_not_know_adds_nothing() {
        let folder = ScratchDirectory::new("modules_seen_unknown");
        let path = folder.write("state.ini", b"[modules]\r\nadded = hexlens, Hexsnap\r\n");
        assert_eq!(load_state(Some(&path)).modules_seen, Some(ModuleSet::NONE.with(Module::Hexsnap)));
    }
}
