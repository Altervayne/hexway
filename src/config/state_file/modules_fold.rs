//! `list` under `[modules]` in `state.ini`: whether the modules' list in the
//! Settings rail was last left `open` or `closed`. It is state, not intent:
//! written only when the person opens or closes it, never by a visit that
//! shows it. Without the key, or with one that cannot be read, it is open.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::super::ini::IniDocument;
use super::super::settings::StoreOperation;
use super::modules_seen::SECTION_MODULES;

const KEY_LIST: &str = "list";
const OPEN: &str = "open";
const CLOSED: &str = "closed";

/// Whether the list was left closed.
pub(super) fn from_document(document: &IniDocument) -> bool {
    let list = document.section(SECTION_MODULES).and_then(|section| section.entry(KEY_LIST));
    list.is_some_and(|list| list.value.trim().eq_ignore_ascii_case(CLOSED))
}

/// Write how the list was left into the `state.ini` at `path`, keeping every
/// other line.
pub fn save_modules_fold(path: &Path, closed: bool) -> Result<(), String> {
    let value = if closed { CLOSED } else { OPEN }.to_owned();
    super::save_state_operations(
        path,
        &[StoreOperation::SetKey { section: SECTION_MODULES.to_owned(), key: KEY_LIST.to_owned(), value }],
    )
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::save_modules_fold;
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{Module, ModuleSet, load_state, save_modules_seen};

    #[test]
    fn the_list_is_kept_as_it_was_left_beside_the_modules_seen() {
        let folder = ScratchDirectory::new("modules_fold");
        let path = folder.write("state.ini", b"[notices]\r\nnew_screen = shown\r\n");
        assert!(!load_state(Some(&path)).modules_list_closed, "open until it is closed");
        let added = ModuleSet::NONE.with(Module::Hexsnap);
        save_modules_seen(&path, added).expect("saved");
        for closed in [true, false] {
            save_modules_fold(&path, closed).expect("saved");
            let state = load_state(Some(&path));
            assert_eq!((state.modules_list_closed, state.modules_seen), (closed, Some(added)));
            assert!(state.dismissed("new_screen"), "the other sections stay");
        }
        save_modules_fold(&path, true).expect("saved");
        save_modules_seen(&path, ModuleSet::ALL).expect("saved");
        assert!(load_state(Some(&path)).modules_list_closed, "a start that keeps the modules leaves the list");
    }

    #[test]
    fn a_value_this_build_does_not_know_is_open() {
        let folder = ScratchDirectory::new("modules_fold_unknown");
        let path = folder.write("state.ini", b"[modules]\r\nlist = half\r\n");
        assert!(!load_state(Some(&path)).modules_list_closed);
    }
}
