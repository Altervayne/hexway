//! The `install.ini` a run writes: under way, each program's old and new
//! files listed together, a module's program the run takes away still
//! listed, and the old version kept with the one it places; or done, exact:
//! Hexway, each module placed, and any program this Setup does not carry,
//! as recorded. It names the folder it is written for and the shortcuts the
//! run leaves.

// -- Crate Imports --
use super::facts::SetupFacts;
use super::module_run::{ModuleWish, RunPrograms};
use crate::app::takeover::unix_now;
use crate::config::{HEXWAY_PROGRAM, INSTALL_RECORD_SCHEMA, InstallRecord, ProgramRecord, SETTINGS_SCHEMA};
use crate::ui::InstallerFlow;

/// The shortcuts the record lists: Hexway's Start menu entry and desktop
/// shortcut, and the Start menu entries of each module, by token.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct RecordLinks {
    pub(super) hexway: [Option<String>; 2],
    pub(super) modules: Vec<(&'static str, Vec<String>)>,
}

/// The record for `programs` going into the folder `facts` names, with the
/// language chosen in Setup and the shortcuts' names, `links`.
pub(super) fn run_record(
    facts: &SetupFacts,
    programs: &RunPrograms,
    language: Option<String>,
    links: &RecordLinks,
    under_way: bool,
) -> InstallRecord {
    let old = facts.record.clone().unwrap_or_default();
    let recorded = |token: &str| old.programs.iter().find(|program| program.token == token);
    let now = unix_now();
    let payload = programs.hexway;
    // While under way, a program's files are the old and new lists together.
    let files = |token: &str, file: &str| {
        let mut files: Vec<String> = match under_way {
            true => recorded(token).map(|program| program.files.clone()).unwrap_or_default(),
            false => Vec::new(),
        };
        if !files.iter().any(|name| name.eq_ignore_ascii_case(file)) {
            files.push(file.to_owned());
        }
        files
    };
    let fresh = facts.flow == InstallerFlow::Install;
    let [shortcut, desktop] = links.hexway.clone();
    let mut records = vec![ProgramRecord {
        token: "hexway".to_owned(),
        version: payload.version.to_owned(),
        settings_schema: SETTINGS_SCHEMA,
        files: files("hexway", HEXWAY_PROGRAM),
        shortcuts: shortcut.into_iter().collect(),
        desktop,
        sha256: payload.sha256.to_owned(),
    }];
    for run in &programs.modules {
        let module = run.module;
        let entries = links.modules.iter().find(|(token, _)| *token == module.token).map(|(_, names)| names.clone());
        match run.wish {
            ModuleWish::Place => records.push(ProgramRecord {
                token: module.token.to_owned(),
                version: run.program.version.to_owned(),
                settings_schema: module.settings_schema,
                files: files(module.token, module.file),
                shortcuts: entries.unwrap_or_default(),
                desktop: None,
                sha256: run.program.sha256.to_owned(),
            }),
            // Still listed until the run is done, so one that dies leaves it
            // known.
            ModuleWish::Remove if under_way => records.extend(recorded(module.token).cloned()),
            ModuleWish::Remove | ModuleWish::Leave => {}
        }
    }
    // A program this Setup does not carry stays as recorded.
    let handled = |token: &str| token == "hexway" || programs.modules.iter().any(|run| run.module.token == token);
    records.extend(old.programs.iter().filter(|program| !handled(&program.token)).cloned());
    InstallRecord {
        schema: INSTALL_RECORD_SCHEMA,
        folder: Some(facts.folder.to_string_lossy().into_owned()),
        version: if under_way { old.version.clone() } else { payload.version.to_owned() },
        installed_at: old.installed_at.filter(|_| !fresh).or(Some(now)),
        updated_at: Some(now),
        installing: under_way.then(|| payload.version.to_owned()),
        language: if fresh { language } else { old.language.clone() },
        programs: records,
    }
}
