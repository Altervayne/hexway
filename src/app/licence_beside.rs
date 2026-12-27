//! The licence files beside this program, as Setup placed them, and the
//! source code's page: what About's Licences group opens.

// -- Std Imports --
use std::path::Path;
use std::sync::OnceLock;

// -- Crate Imports --
use crate::config::{LICENCE_FILE, THIRD_PARTY_FILE, source_address};
use crate::ui::LicenceFacts;

/// What About's Licences group opens in this copy, read once: Setup changes
/// the files only while no program of the folder runs.
pub(super) fn licence_facts() -> LicenceFacts {
    static FACTS: OnceLock<LicenceFacts> = OnceLock::new();
    FACTS.get_or_init(|| facts_in(std::env::current_exe().ok().as_deref().and_then(Path::parent))).clone()
}

/// The same for a program in `folder`.
fn facts_in(folder: Option<&Path>) -> LicenceFacts {
    let there = |name: &str| {
        let file = folder?.join(name);
        file.is_file().then(|| file.display().to_string())
    };
    LicenceFacts { licence: there(LICENCE_FILE), third_party: there(THIRD_PARTY_FILE), source: source_address() }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::facts_in;
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::config::LICENCE_FILE;

    #[test]
    fn a_file_is_offered_only_when_it_stands_beside_the_program() {
        let scratch = ScratchFolder::new("licence_beside");
        assert!(facts_in(None).licence.is_none() && facts_in(Some(&scratch.path)).licence.is_none());
        std::fs::write(scratch.path.join(LICENCE_FILE), "text").expect("scratch");
        let facts = facts_in(Some(&scratch.path));
        assert_eq!(facts.licence, Some(scratch.path.join(LICENCE_FILE).display().to_string()));
        assert_eq!(facts.third_party, None, "each file by itself");
    }
}
