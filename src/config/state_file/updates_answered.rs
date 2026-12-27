//! `[updates]` in `state.ini`: `setup_answer_of`, when the install was made
//! whose answer on looking for updates Hexway is done with, so the answer the
//! install record still holds is never taken again.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::super::ini::IniDocument;
use super::super::settings::StoreOperation;
use super::{format_instant, parse_instant};

const SECTION_UPDATES: &str = "updates";
const KEY_ANSWER_OF: &str = "setup_answer_of";

/// The install whose answer is done with, in seconds since 1970 UTC.
pub(super) fn from_document(document: &IniDocument) -> Option<i64> {
    parse_instant(document.section(SECTION_UPDATES)?.entry(KEY_ANSWER_OF)?.value.trim())
}

/// Write in the `state.ini` at `path`, keeping every other line, that the
/// answer given with the install made at `installed_at` is done with.
pub fn save_updates_answered(path: &Path, installed_at: i64) -> Result<(), String> {
    let value = format_instant(installed_at).ok_or("the install names no moment")?;
    let (section, key) = (SECTION_UPDATES.to_owned(), KEY_ANSWER_OF.to_owned());
    super::save_state_operations(path, &[StoreOperation::SetKey { section, key, value }])
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::save_updates_answered;
    use crate::config::load_state;
    use crate::config::scratch::ScratchDirectory;

    #[test]
    fn the_install_answered_for_is_read_back_and_the_other_sections_stay() {
        let folder = ScratchDirectory::new("updates_answered");
        let path = folder.write("state.ini", b"[notices]\r\nnew_screen = shown\r\n");
        assert_eq!(load_state(Some(&path)).updates_answered, None);
        save_updates_answered(&path, 1_791_288_000).expect("saved");
        let state = load_state(Some(&path));
        assert_eq!(state.updates_answered, Some(1_791_288_000));
        assert!(state.dismissed("new_screen"));
    }
}
