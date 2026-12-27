//! Which folder is Hexway's install, for Setup, the uninstaller and About
//! alike. A folder is the install only when it is a plain folder, not a link,
//! and the `install.ini` in it names that same folder as the file system
//! resolves it; a record without a folder, as the first installs wrote it,
//! counts only in the default folder. Registry values and shortcuts only say
//! where to look: a copied or moved folder carries a record naming somewhere
//! else, and is no install, so nothing acts in it.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use crate::app::uninstall::is_link;
use crate::config::{INSTALL_RECORD_FILE_NAME, InstallRecord, InstallRecordRead, load_install_record};
use crate::platform::default_install_folder;

/// The prefix the file system resolves a local path with.
const VERBATIM: &str = r"\\?\";
const VERBATIM_SHARE: &str = r"\\?\UNC\";

/// `path` as the file system resolves it, without the verbatim prefix:
/// `D:\Apps\Hexway`. `None` when it is not there, or resolves to a share.
pub(in crate::app) fn resolved_folder(path: &Path) -> Option<PathBuf> {
    let resolved = std::fs::canonicalize(path).ok()?;
    let text = resolved.to_str()?;
    if text.starts_with(VERBATIM_SHARE) {
        return None;
    }
    Some(PathBuf::from(text.strip_prefix(VERBATIM).unwrap_or(text)))
}

/// `path` as the file system would resolve it once made: its deepest part
/// that is there resolved, then the rest as written. `None` when no part
/// is there, or it resolves to a share.
pub(in crate::app) fn resolved_plan(path: &Path) -> Option<PathBuf> {
    let there = path.ancestors().find(|ancestor| !ancestor.as_os_str().is_empty() && ancestor.exists())?;
    let rest = path.strip_prefix(there).ok()?;
    Some(resolved_folder(there)?.join(rest))
}

/// The names Setup's check of a new install folder writes and takes away,
/// which repair and uninstall remove when a run died between the two.
pub(in crate::app) const PROBE_NAMES: [&str; 2] = [".hexway-probe", ".hexway-probe-link"];

/// The record of the version from before an update, kept beside its programs
/// until the new one proved it runs; the uninstaller knows the name too.
pub(in crate::app) const KEPT_RECORD_NAME: &str = "install.kept.ini";

/// Whether two paths, both resolved or both as written, name one place, in
/// any case.
pub(in crate::app) fn same_path_text(first: &Path, second: &Path) -> bool {
    let text = |path: &Path| path.to_string_lossy().trim_end_matches('\\').to_lowercase();
    text(first) == text(second)
}

/// The record of the install in `folder`, when `folder` is one: a plain
/// folder whose record names it, or a record of the first installs in the
/// default folder.
pub(in crate::app) fn trusted_record(folder: &Path) -> Option<InstallRecord> {
    trusted_record_against(folder, default_install_folder().as_deref())
}

/// `trusted_record`, the default folder given.
pub(in crate::app) fn trusted_record_against(folder: &Path, default: Option<&Path>) -> Option<InstallRecord> {
    match read_install(folder, default) {
        InstallRead::Trusted(record) => Some(record),
        InstallRead::NoInstall | InstallRead::Unreadable => None,
    }
}

/// What a folder says of the install it may be.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::app) enum InstallRead {
    /// No plain folder, no record, or a record naming another folder.
    NoInstall,
    /// A record is there, and cannot be read or decoded.
    Unreadable,
    Trusted(InstallRecord),
}

/// Read what `folder` says of its install, the default folder given.
pub(in crate::app) fn read_install(folder: &Path, default: Option<&Path>) -> InstallRead {
    if std::fs::symlink_metadata(folder).map_or(true, |metadata| is_link(&metadata) || !metadata.is_dir()) {
        return InstallRead::NoInstall;
    }
    let Some(resolved) = resolved_folder(folder) else {
        return InstallRead::NoInstall;
    };
    let record = match load_install_record(&resolved.join(INSTALL_RECORD_FILE_NAME)) {
        InstallRecordRead::Here { record, .. } => record,
        InstallRecordRead::Absent => return InstallRead::NoInstall,
        InstallRecordRead::Unreadable(_) => return InstallRead::Unreadable,
    };
    let names_it = match &record.folder {
        Some(named) => same_path_text(Path::new(named), &resolved),
        None => default.and_then(resolved_folder).is_some_and(|default| same_path_text(&default, &resolved)),
    };
    if names_it { InstallRead::Trusted(record) } else { InstallRead::NoInstall }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{resolved_folder, resolved_plan, same_path_text, trusted_record_against};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use std::path::Path;

    fn record(folder: Option<&Path>) -> String {
        let named = folder.map(|folder| format!("folder = {}\r\n", folder.display())).unwrap_or_default();
        format!("[install]\r\nschema = 1\r\n{named}version = 1.0.0\r\n\r\n[program.hexway]\r\nfiles = hexway.exe\r\n")
    }

    #[test]
    fn a_folder_is_the_install_only_when_its_record_names_it() {
        let scratch = ScratchFolder::new("trust");
        let folder = scratch.path.join("Hexway");
        std::fs::create_dir_all(&folder).expect("scratch");
        let resolved = resolved_folder(&folder).expect("resolved");
        assert!(!resolved.to_string_lossy().starts_with(r"\\?\"), "{}", resolved.display());
        assert_eq!(trusted_record_against(&folder, None), None, "no record");
        std::fs::write(folder.join("install.ini"), record(Some(&resolved))).expect("record");
        assert!(trusted_record_against(&folder, None).is_some());
        let upper = std::path::PathBuf::from(folder.to_string_lossy().to_uppercase());
        assert!(trusted_record_against(&upper, None).is_some(), "any case");
        let copied = scratch.path.join("Copy");
        std::fs::create_dir_all(&copied).expect("scratch");
        std::fs::copy(folder.join("install.ini"), copied.join("install.ini")).expect("copied");
        assert_eq!(trusted_record_against(&copied, None), None, "a copied folder names another place");
        let linked = scratch.path.join("Linked");
        scratch.junction(&linked, &folder);
        assert_eq!(trusted_record_against(&linked, None), None, "a link is never the install");
    }

    #[test]
    fn a_record_of_the_first_installs_counts_in_the_default_folder_only() {
        let scratch = ScratchFolder::new("trust_first");
        let default = scratch.path.join("Programs").join("Hexway");
        let elsewhere = scratch.path.join("Elsewhere");
        for folder in [&default, &elsewhere] {
            std::fs::create_dir_all(folder).expect("scratch");
            std::fs::write(folder.join("install.ini"), record(None)).expect("record");
        }
        assert!(trusted_record_against(&default, Some(&default)).is_some());
        assert_eq!(trusted_record_against(&elsewhere, Some(&default)), None);
        assert_eq!(trusted_record_against(&default, None), None, "no default folder known");
    }

    #[test]
    fn a_folder_not_yet_made_resolves_from_its_deepest_part_there() {
        let scratch = ScratchFolder::new("plan");
        let planned = scratch.path.join("New").join("Hexway");
        let resolved = resolved_plan(&planned).expect("planned");
        assert!(resolved.ends_with(r"New\Hexway"));
        assert!(same_path_text(resolved.parent().and_then(Path::parent).expect("parent"), &resolved_folder(&scratch.path).expect("scratch")));
        assert_eq!(resolved_plan(Path::new(r"Q:\nowhere\Hexway")).is_some(), Path::new(r"Q:\").exists());
    }
}
