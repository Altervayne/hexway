//! What Setup finds before its first page: what is installed (the program's
//! own version resource first, the record's when there is no program),
//! whether an install was left half done, the running Hexways (where they
//! run from, whether one holds the taskbar, what it is busy with), Start
//! with Windows, the room on the drive, whether settings from before are
//! there, and whether Setup runs elevated. Read quickly, on the UI thread,
//! once, the running Hexways again when the run begins; nothing here
//! changes anything.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::payload::{PayloadProgram, download_page};
use super::versions::{dotted, flow_over};
use crate::app::busy_marks::BusyMarks;
use crate::config::{
    HEXWAY_PROGRAM, INSTALL_RECORD_FILE_NAME, InstallRecord, InstallRecordRead, VersionChange,
    default_settings_paths, load_install_record,
};
use crate::platform::{
    SIGN_IN_RUN, free_space, program_version, read_run_value, running_hexways, runs_elevated, starts_program,
};
use crate::ui::{InstallerFacts, InstallerFlow};

/// The folders a setup stages files in, inside the install folder.
pub(super) const INCOMING: &str = ".incoming";
pub(super) const PREVIOUS: &str = ".previous";

/// What Setup found, and what it shows of it.
#[derive(Clone, Debug)]
pub(super) struct SetupFacts {
    pub(super) shown: InstallerFacts,
    pub(super) flow: InstallerFlow,
    pub(super) version_change: Option<VersionChange>,
    pub(super) folder: PathBuf,
    /// The record as read, when there is one.
    pub(super) record: Option<InstallRecord>,
    /// The programs of the Hexways running now, to open again when a run
    /// stops after they quit.
    pub(super) running_programs: Vec<PathBuf>,
    /// The command Start with Windows runs, when it is on.
    pub(super) run_value: Option<String>,
    pub(super) settings_found: bool,
}

/// Find what Setup needs, for `payload` going into `folder`.
pub(super) fn gather(payload: &PayloadProgram, folder: PathBuf) -> SetupFacts {
    let program = folder.join(HEXWAY_PROGRAM);
    let record = match load_install_record(&folder.join(INSTALL_RECORD_FILE_NAME)) {
        InstallRecordRead::Here { record, .. } => Some(record),
        InstallRecordRead::Absent | InstallRecordRead::Unreadable(_) => None,
    };
    let installed = program_version(&program)
        .map(dotted)
        .or_else(|| record.as_ref().map(|record| record.version.clone()).filter(|version| !version.is_empty()));
    let (flow, version_change) = flow_over(payload.version, installed.as_deref());
    let unfinished = record.as_ref().is_some_and(InstallRecord::interrupted)
        || [INCOMING, PREVIOUS].iter().any(|staging| folder.join(staging).exists());
    let run_value = read_run_value(SIGN_IN_RUN).ok().flatten();
    let run_other = run_value.as_deref().is_some_and(|command| !starts_program(command, &program));
    let settings_found = default_settings_paths().is_some_and(|paths| paths.settings_file.exists());
    let shown = InstallerFacts {
        version: payload.version.to_owned(),
        installed,
        folder: folder.display().to_string(),
        size: payload.bytes.len() as u64,
        drive: drive_of(&folder),
        elevated: runs_elevated(),
        unfinished,
        run_other,
        download_page: download_page().is_some(),
        ..InstallerFacts::default()
    };
    let mut facts = SetupFacts {
        shown,
        flow,
        version_change,
        folder,
        record,
        running_programs: Vec::new(),
        run_value,
        settings_found: settings_found && flow == InstallerFlow::Install,
    };
    read_running(&mut facts);
    check_space(&mut facts.shown, &facts.folder);
    facts
}

/// Read the running Hexways into `facts`: where they run from, whether one
/// holds the taskbar, what they are busy with. Again when the run begins,
/// so a Hexway started since the first page counts.
pub(super) fn read_running(facts: &mut SetupFacts) {
    let running = running_hexways();
    facts.running_programs = running.iter().filter_map(|hexway| hexway.program()).collect();
    let marks = running
        .iter()
        .fold(BusyMarks::default(), |marks, hexway| marks.joined(BusyMarks::from_bits(hexway.busy_marks())));
    let shown = &mut facts.shown;
    shown.running = !running.is_empty();
    shown.holding = marks.holds_taskbar;
    shown.busy = marks.busy();
    shown.bluetooth_guard = marks.bluetooth;
    shown.other_folder = facts
        .running_programs
        .iter()
        .filter_map(|running| running.parent())
        .find(|parent| !same_folder(parent, &facts.folder))
        .map(|parent| parent.display().to_string());
}

/// What a Setup that carries nothing whole shows: only that, and where to
/// download it again.
pub(super) fn damaged(folder: PathBuf) -> SetupFacts {
    SetupFacts {
        shown: InstallerFacts { download_page: download_page().is_some(), ..InstallerFacts::default() },
        flow: InstallerFlow::Install,
        version_change: None,
        folder,
        record: None,
        running_programs: Vec::new(),
        run_value: None,
        settings_found: false,
    }
}

/// Read the room on the install's drive again into `shown`.
pub(super) fn check_space(shown: &mut InstallerFacts, folder: &Path) {
    shown.free = free_space(folder);
    // The new program is staged beside the installed one, which frees its
    // room only after the swap.
    shown.space_short = shown.free.is_some_and(|free| free < shown.size);
}

/// Whether two folders are one, as the file system names them.
fn same_folder(first: &Path, second: &Path) -> bool {
    let resolved = |path: &Path| {
        std::fs::canonicalize(path).map_or_else(|_| path.to_string_lossy().to_lowercase(), |path| path.to_string_lossy().to_lowercase())
    };
    resolved(first) == resolved(second)
}

/// The drive `folder` is on, as the page names it: `C:\`.
fn drive_of(folder: &Path) -> String {
    folder
        .components()
        .next()
        .map(|component| format!("{}\\", component.as_os_str().to_string_lossy()))
        .unwrap_or_default()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{drive_of, same_folder};
    use std::path::Path;

    #[test]
    fn the_drive_is_named_as_the_page_writes_it() {
        assert_eq!(drive_of(Path::new(r"C:\Users\Me\AppData\Local\Programs\Hexway")), r"C:\");
        assert_eq!(drive_of(Path::new(r"D:\Hexway")), r"D:\");
    }

    #[test]
    fn a_folder_is_the_same_in_any_case_and_another_is_not() {
        let temp = std::env::temp_dir();
        let upper = Path::new(&temp.to_string_lossy().to_uppercase()).to_path_buf();
        assert!(same_folder(&temp, &upper));
        assert!(!same_folder(&temp, &temp.join("elsewhere")));
    }
}
