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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RecordLinks, run_record};
    use crate::app::installer::facts::{SetupPlaces, damaged};
    use crate::app::installer::folder_rules::FolderPlaces;
    use crate::app::installer::module_run::{ModuleRun, ModuleWish, RunPrograms};
    use crate::app::installer::payload::PayloadProgram;
    use crate::config::{HEXPICK_PROGRAM, InstallRecord, ProgramRecord};
    use crate::ui::InstallerFlow;

    const HEXWAY: PayloadProgram = PayloadProgram { name: "hexway.exe", bytes: b"w", sha256: "", version: "1.2.0" };
    const HEXPICK: PayloadProgram = PayloadProgram { name: "hexpick.exe", bytes: b"p", sha256: "", version: "1.2.0" };

    fn tokens(record: &InstallRecord) -> Vec<&str> {
        record.programs.iter().map(|program| program.token.as_str()).collect()
    }

    #[test]
    fn a_module_being_removed_stays_listed_while_under_way_and_goes_once_done() {
        let setting = SetupPlaces { default_folder: r"C:\Scratch\Hexway".into(), places: FolderPlaces::default() };
        let mut facts = damaged(&setting);
        facts.flow = InstallerFlow::Update;
        let program = |token: &str, file: &str| ProgramRecord { token: token.to_owned(), files: vec![file.to_owned()], ..ProgramRecord::default() };
        let other = ProgramRecord { token: "hexsnap".to_owned(), ..ProgramRecord::default() };
        let programs = vec![program("hexway", "hexway.exe"), program("hexpick", "hexpick.exe"), other];
        facts.record = Some(InstallRecord { version: "1.1.0".to_owned(), programs, ..InstallRecord::default() });
        let removed = ModuleRun { module: &HEXPICK_PROGRAM, program: &HEXPICK, installed: true, wish: ModuleWish::Remove };
        let run = RunPrograms { hexway: &HEXWAY, modules: vec![removed] };
        let under_way = run_record(&facts, &run, None, &RecordLinks::default(), true);
        assert_eq!(tokens(&under_way), ["hexway", "hexpick", "hexsnap"], "a run that dies leaves it known");
        assert_eq!(under_way.installing.as_deref(), Some("1.2.0"));
        let done = run_record(&facts, &run, None, &RecordLinks::default(), false);
        assert_eq!(tokens(&done), ["hexway", "hexsnap"], "a program this Setup does not carry stays");
        let placed = ModuleRun { wish: ModuleWish::Place, ..removed };
        let kept = run_record(&facts, &RunPrograms { hexway: &HEXWAY, modules: vec![placed] }, None, &RecordLinks::default(), false);
        assert_eq!(tokens(&kept), ["hexway", "hexpick", "hexsnap"]);
        assert_eq!(kept.programs[1].version, "1.2.0");
    }
}
