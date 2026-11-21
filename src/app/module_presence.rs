//! Which modules this install carries, read once as Hexway starts. Presence
//! comes from the install record only: a module the record lists is there,
//! and a copy that is no install carries none. Nothing here asks whether a
//! module runs, and nothing gates a module's own process on it.

// -- Crate Imports --
use crate::app::uninstall::installed_record;
use crate::config::{HEXPICK_PROGRAM, InstallRecord};

/// The modules the install record lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct ModulePresence {
    /// Hexpick: the editor offers "Pick from screen".
    pub(in crate::app) hexpick: bool,
}

impl ModulePresence {
    /// The presence the record of the install this program sits in gives:
    /// none when it is not the installed copy.
    pub(in crate::app) fn read() -> ModulePresence {
        Self::of(installed_record().as_ref())
    }

    /// The presence the install in `folder` gives, the default folder given.
    #[cfg(test)]
    fn read_in(folder: &std::path::Path, default: Option<&std::path::Path>) -> ModulePresence {
        Self::of(crate::app::install_folder::trusted_record_against(folder, default).as_ref())
    }

    /// The presence `record` gives: none without one.
    fn of(record: Option<&InstallRecord>) -> ModulePresence {
        ModulePresence { hexpick: record.is_some_and(|record| record.lists(&HEXPICK_PROGRAM)) }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::ModulePresence;
    use crate::app::install_folder::resolved_folder;
    use crate::app::uninstall::scratch_harness::ScratchFolder;

    /// A record naming `folder`, with the program sections `programs` adds.
    fn write_record(folder: &std::path::Path, programs: &str) {
        let named = resolved_folder(folder).expect("the folder resolves");
        let record = format!(
            "[install]\r\nschema = 1\r\nfolder = {}\r\nversion = 1.0.0\r\n\r\n[program.hexway]\r\nfiles = hexway.exe\r\n{programs}",
            named.display()
        );
        std::fs::write(folder.join("install.ini"), record).expect("record written");
    }

    #[test]
    fn hexpick_is_present_only_when_the_install_record_lists_it() {
        let scratch = ScratchFolder::new("module-presence-listed");
        write_record(&scratch.path, "\r\n[program.hexpick]\r\nfiles = hexpick.exe\r\n");
        assert!(ModulePresence::read_in(&scratch.path, None).hexpick, "listed: present");

        let without = ScratchFolder::new("module-presence-unlisted");
        write_record(&without.path, "");
        assert!(!ModulePresence::read_in(&without.path, None).hexpick, "not listed: absent");
    }

    #[test]
    fn a_folder_without_a_trusted_record_carries_no_module() {
        let scratch = ScratchFolder::new("module-presence-none");
        assert!(!ModulePresence::read_in(&scratch.path, None).hexpick, "no record");

        // A record naming somewhere else is a copied folder, and no install.
        let record = "[install]\r\nschema = 1\r\nfolder = C:\\Elsewhere\\Hexway\r\nversion = 1.0.0\r\n\r\n[program.hexpick]\r\nfiles = hexpick.exe\r\n";
        std::fs::write(scratch.path.join("install.ini"), record).expect("record written");
        assert!(!ModulePresence::read_in(&scratch.path, None).hexpick, "a copied record");
    }
}
