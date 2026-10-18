//! The line that says where Hexway goes, in full, with its size. On a fresh
//! install Change... sits at its end, Default folder before it once the
//! folder is not Setup's own, and the one refusal a pick or the run met runs
//! under it, beside the room on the drive when it is short. Update and repair
//! show the installed folder with no button: moving Hexway is uninstalling
//! and installing again.

// -- Crate Imports --
use super::copy;
use super::model::{FolderRefusal, FolderRefused, InstallerFacts};
use super::page::{Part, WhereNote, megabytes};
use crate::locale::Catalog;

/// The folder line for `facts`; `choosable` on a fresh install.
pub(in crate::ui) fn where_line(facts: &InstallerFacts, choosable: bool, disabled: bool, catalog: &Catalog) -> Part {
    let size = megabytes(facts.size, catalog);
    let mut notes = Vec::new();
    if let Some(refused) = facts.refused.as_ref().filter(|_| choosable) {
        notes.push(WhereNote { text: refusal_words(refused, catalog), try_again: false });
    }
    if facts.space_short && choosable {
        let free = megabytes(facts.free.unwrap_or(0), catalog);
        notes.push(WhereNote { text: catalog.fill(copy::SPACE, [&size, &facts.drive, &free]), try_again: true });
    }
    Part::Where {
        text: catalog.fill(copy::INSTALL_WHERE, [&facts.folder, &size]),
        default: choosable && !facts.folder_default,
        change: choosable,
        disabled,
        notes,
    }
}

/// The one line that says why `refused` cannot hold Hexway.
pub(in crate::ui) fn refusal_words(refused: &FolderRefused, catalog: &Catalog) -> String {
    let key = match refused.refusal {
        FolderRefusal::Network => copy::FOLDER_NETWORK,
        FolderRefusal::Removable => copy::FOLDER_REMOVABLE,
        FolderRefusal::HardLinks => copy::FOLDER_HARD_LINKS,
        FolderRefusal::Administrator => copy::FOLDER_ADMINISTRATOR,
        FolderRefusal::Shared => copy::FOLDER_SHARED,
        FolderRefusal::MadeElsewhere => copy::FOLDER_MADE_ELSEWHERE,
        FolderRefusal::BadName => copy::FOLDER_BAD_NAME,
        FolderRefusal::CannotReach => copy::FOLDER_CANNOT_REACH,
        FolderRefusal::Settings => copy::FOLDER_SETTINGS,
        FolderRefusal::Roams => copy::FOLDER_ROAMS,
        FolderRefusal::LowRights => copy::FOLDER_LOW_RIGHTS,
        FolderRefusal::Temp => copy::FOLDER_TEMP,
        FolderRefusal::OneDrive => copy::FOLDER_ONEDRIVE,
        FolderRefusal::OwnFiles => copy::FOLDER_OWN_FILES,
        FolderRefusal::OtherProgram => copy::FOLDER_OTHER_PROGRAM,
        FolderRefusal::OtherAccount => copy::FOLDER_OTHER_ACCOUNT,
        FolderRefusal::NotWritable => copy::FOLDER_NOT_WRITABLE,
        FolderRefusal::NotEmpty => return catalog.fill(copy::FOLDER_NOT_EMPTY, [&refused.folder]),
        FolderRefusal::Link => copy::FOLDER_LINK,
        FolderRefusal::TooLong => copy::FOLDER_TOO_LONG,
    };
    catalog.text(key).to_owned()
}
