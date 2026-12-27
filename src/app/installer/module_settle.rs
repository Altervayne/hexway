//! What a run does to the modules once the install stands, where nothing is
//! put back any more: a module that is part of Hexway's own program and that
//! the run adds is listed in the record, and the clipboard history goes when
//! the person asked for that and Hexboard is not in the install. Hexboard is
//! listed only after its settings say recording is off, so its panel asks
//! before it records again, whatever an install before left; until then no
//! record names it, so a run that dies on the way leaves it out rather than
//! recording.
//! None of it fails the run: what could not be done is said in Setup's
//! report.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::module_run::{ModuleRun, RunPrograms};
use super::run_record::module_record;
use super::setup_report::SetupReport;
use crate::config::{
    HEXBOARD_FILE, HEXWAY_PROGRAM, InstallRecord, Module, StoreError, delete_history, forget_consent, hexboard_store_path, save_install_record,
    side_settings_paths,
};
use crate::ui::ModulesUndone;

/// Where Hexboard's settings and store are, when Windows names their folders.
#[derive(Clone, Debug, Default)]
pub(super) struct HexboardPlaces {
    pub(super) settings: Option<PathBuf>,
    pub(super) store: Option<PathBuf>,
}

impl HexboardPlaces {
    /// The places on this PC.
    pub(super) fn this_pc() -> HexboardPlaces {
        let settings = side_settings_paths(HEXBOARD_FILE).map(|paths| paths.settings_file);
        HexboardPlaces { settings, store: hexboard_store_path() }
    }
}

/// Settle the modules of `programs`: list the ones it adds in the record, at
/// its path, then delete the clipboard history when the person asked, unless
/// `hexway_runs` again. Returns what of it was not done.
pub(super) fn settle_modules(
    programs: &RunPrograms,
    places: &HexboardPlaces,
    record: (PathBuf, InstallRecord),
    hexway_runs: bool,
    report: &SetupReport,
) -> ModulesUndone {
    let not_added = !list_added(programs, places, record, report);
    ModulesUndone { not_added, ..delete_asked(programs, places, hexway_runs, report) }
}

/// List the modules `programs` adds in the record at `path`, which holds
/// `record`; whether each is listed.
fn list_added(
    programs: &RunPrograms,
    places: &HexboardPlaces,
    (path, mut record): (PathBuf, InstallRecord),
    report: &SetupReport,
) -> bool {
    let added: Vec<_> = programs
        .awaiting()
        .filter(|run| asks_again(run, places, report))
        .map(|run| module_record(run, programs.hexway, vec![HEXWAY_PROGRAM.to_owned()], Vec::new()))
        .collect();
    let refused = added.len() < programs.awaiting().count();
    if added.is_empty() {
        return !refused;
    }
    record.programs.extend(added);
    let listed = report.checked("hexway: listing the added modules in install.ini", save_install_record(&path, &record));
    listed.is_ok() && !refused
}

/// Whether `run`'s module can be listed: Hexboard only once its settings say
/// recording is off.
fn asks_again(run: &ModuleRun, places: &HexboardPlaces, report: &SetupReport) -> bool {
    if run.module.module != Module::Hexboard {
        return true;
    }
    let Some(settings) = &places.settings else {
        report.note("hexway: Hexboard is not added: Windows names no settings folder".to_owned());
        return false;
    };
    report.checked("hexway: turning Hexboard's recording off until the person says yes", forget_consent(settings)).is_ok()
}

/// Delete the clipboard history when `programs` says so. While a Hexway runs
/// again it stays. What that was asked to go is left, one behind a link apart:
/// no later try deletes it.
fn delete_asked(programs: &RunPrograms, places: &HexboardPlaces, hexway_runs: bool, report: &SetupReport) -> ModulesUndone {
    if !programs.deletes_history() {
        return ModulesUndone::default();
    }
    let mut history_linked = false;
    let (gone, line) = match (&places.store, hexway_runs) {
        (_, true) => (false, "hexway: the clipboard history stays: Hexway runs again".to_owned()),
        (None, false) => (false, "hexway: the clipboard history was not deleted: Windows names no folder for it".to_owned()),
        (Some(store), false) => match delete_history(store) {
            Ok(0) => (true, "hexway: the clipboard history is deleted".to_owned()),
            Ok(left) => (false, format!("hexway: the clipboard history is deleted but for {left} files that would not go")),
            Err(error) => {
                history_linked = matches!(error, StoreError::Linked);
                (false, format!("hexway: the clipboard history was not deleted: {error}"))
            }
        },
    };
    report.note(line);
    ModulesUndone { history_left: !gone && !history_linked, history_linked, ..ModulesUndone::default() }
}
