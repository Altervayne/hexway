//! The `install.ini` a run writes: under way, the old and new files listed
//! together and the old version kept with the one it places, or done, exact.
//! It names the folder it is written for and the shortcuts the run leaves.

// -- Crate Imports --
use super::facts::SetupFacts;
use super::payload::PayloadProgram;
use crate::app::takeover::unix_now;
use crate::config::{HEXWAY_PROGRAM, INSTALL_RECORD_SCHEMA, InstallRecord, ProgramRecord, SETTINGS_SCHEMA};
use crate::ui::InstallerFlow;

/// The record for `payload` going into the folder `facts` names, with the
/// language chosen in Setup and the Start menu's and the desktop's
/// shortcut names, `links`.
pub(super) fn run_record(
    facts: &SetupFacts,
    payload: &PayloadProgram,
    language: Option<String>,
    links: [Option<String>; 2],
    under_way: bool,
) -> InstallRecord {
    let old = facts.record.clone().unwrap_or_default();
    let now = unix_now();
    let mut files: Vec<String> = old.programs.iter().flat_map(|program| program.files.clone()).collect();
    if !under_way || !files.iter().any(|name| name.eq_ignore_ascii_case(HEXWAY_PROGRAM)) {
        files = vec![HEXWAY_PROGRAM.to_owned()];
    }
    let fresh = facts.flow == InstallerFlow::Install;
    let [shortcut, desktop] = links;
    InstallRecord {
        schema: INSTALL_RECORD_SCHEMA,
        folder: Some(facts.folder.to_string_lossy().into_owned()),
        version: if under_way { old.version.clone() } else { payload.version.to_owned() },
        installed_at: old.installed_at.filter(|_| !fresh).or(Some(now)),
        updated_at: Some(now),
        installing: under_way.then(|| payload.version.to_owned()),
        language: if fresh { language } else { old.language.clone() },
        programs: vec![ProgramRecord {
            token: "hexway".to_owned(),
            version: payload.version.to_owned(),
            settings_schema: SETTINGS_SCHEMA,
            files,
            shortcut,
            desktop,
            sha256: payload.sha256.to_owned(),
        }],
    }
}
