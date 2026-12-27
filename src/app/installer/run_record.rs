//! The `install.ini` a run writes: under way, each program's old and new
//! files listed together, a module's program the run takes away still
//! listed, and the old version kept with the one it places; or done, exact:
//! Hexway with the licence files beside it, each module placed, and any program
//! this Setup does not carry, as recorded. A module that is part of Hexway's own
//! program names that program and its hash: an older Setup writes back what it
//! read, and no blank value can be written. One the run adds is left out here
//! and listed once the install stands (`module_settle`). The record of a finished run names the modules put
//! before the person, so the modules page is met once for each; an older
//! version that goes in shows no page, and names none. It names the folder it
//! is written for and the shortcuts the run leaves.

// -- Crate Imports --
use super::facts::SetupFacts;
use super::module_run::{ModuleRun, ModuleWish, RunPrograms};
use super::payload::PayloadProgram;
use crate::app::takeover::unix_now;
use crate::config::{HEXWAY_PROGRAM, INSTALL_RECORD_SCHEMA, InstallRecord, LICENCE_FILES, ProgramRecord, SETTINGS_SCHEMA};
use crate::ui::InstallerFlow;

/// The shortcuts the record lists: Hexway's Start menu entry and desktop
/// shortcut, and the Start menu entries of each module, by token.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct RecordLinks {
    pub(super) hexway: [Option<String>; 2],
    pub(super) modules: Vec<(&'static str, Vec<String>)>,
}

/// What the person answered on Setup's first page that the record carries to
/// Hexway.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Answers {
    /// The language they chose, when Windows shows another.
    pub(super) language: Option<String>,
    /// Whether Hexway looks for updates; none when the page did not ask.
    pub(super) look_for_updates: Option<bool>,
}

/// The record for `programs` going into the folder `facts` names, with the
/// person's `answers` and the shortcuts' names, `links`.
pub(super) fn run_record(
    facts: &SetupFacts,
    programs: &RunPrograms,
    answers: &Answers,
    links: &RecordLinks,
    under_way: bool,
) -> InstallRecord {
    let old = facts.record.clone().unwrap_or_default();
    let recorded = |token: &str| old.programs.iter().find(|program| program.token == token);
    let now = unix_now();
    let payload = programs.hexway;
    // While under way, a program's files are the old and new lists together.
    let files = |token: &str, placed: &[&str]| {
        let mut files: Vec<String> = match under_way {
            true => recorded(token).map(|program| program.files.clone()).unwrap_or_default(),
            false => Vec::new(),
        };
        for file in placed {
            if !files.iter().any(|name| name.eq_ignore_ascii_case(file)) {
                files.push((*file).to_owned());
            }
        }
        files
    };
    let own: Vec<&str> = std::iter::once(HEXWAY_PROGRAM).chain(LICENCE_FILES).collect();
    let fresh = facts.flow == InstallerFlow::Install;
    let [shortcut, desktop] = links.hexway.clone();
    let mut records = vec![ProgramRecord {
        token: "hexway".to_owned(),
        version: payload.version.to_owned(),
        settings_schema: SETTINGS_SCHEMA,
        files: files("hexway", &own),
        shortcuts: shortcut.into_iter().collect(),
        desktop,
        sha256: payload.sha256.to_owned(),
    }];
    for run in &programs.modules {
        let module = run.module;
        let entries = links.modules.iter().find(|(token, _)| *token == module.token).map(|(_, names)| names.clone());
        match run.wish {
            ModuleWish::Place if run.awaits() => {}
            ModuleWish::Place => {
                let files = files(module.token, &[module.file.unwrap_or(HEXWAY_PROGRAM)]);
                records.push(module_record(run, payload, files, entries.unwrap_or_default()));
            }
            // Still listed until the run is done, so one that dies leaves it
            // known.
            ModuleWish::Remove if under_way => records.extend(recorded(module.token).cloned()),
            ModuleWish::Remove | ModuleWish::Leave => {}
        }
    }
    // A program this Setup does not carry stays as recorded.
    let handled = |token: &str| token == "hexway" || programs.modules.iter().any(|run| run.module.token == token);
    records.extend(old.programs.iter().filter(|program| !handled(&program.token)).cloned());
    let mut offered = old.modules_offered.clone();
    // A flow whose record lacks one of them goes through the page.
    if facts.flow != InstallerFlow::Older && !under_way {
        let rows = facts.shown.modules.iter().map(|module| module.token.to_owned());
        offered.extend(rows.filter(|token| !old.modules_offered.contains(token)));
    }
    InstallRecord {
        schema: INSTALL_RECORD_SCHEMA,
        folder: Some(facts.folder.to_string_lossy().into_owned()),
        version: if under_way { old.version.clone() } else { payload.version.to_owned() },
        installed_at: old.installed_at.filter(|_| !fresh).or(Some(now)),
        updated_at: Some(now),
        installing: under_way.then(|| payload.version.to_owned()),
        language: if fresh { answers.language.clone() } else { old.language.clone() },
        // A run that dies asks again.
        look_for_updates: answers.look_for_updates.filter(|_| !under_way).or(old.look_for_updates),
        modules_offered: offered,
        programs: records,
    }
}

/// The section of `run`'s module, placed with `files` and `shortcuts`: of its
/// own program, or of `hexway`'s when it is part of that.
pub(super) fn module_record(
    run: &ModuleRun,
    hexway: &PayloadProgram,
    files: Vec<String>,
    shortcuts: Vec<String>,
) -> ProgramRecord {
    let program = run.program.unwrap_or(hexway);
    ProgramRecord {
        token: run.module.token.to_owned(),
        version: program.version.to_owned(),
        settings_schema: run.module.settings_schema,
        files,
        shortcuts,
        desktop: None,
        sha256: program.sha256.to_owned(),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Answers, RecordLinks, run_record};
    use crate::app::installer::facts::{SetupPlaces, damaged};
    use crate::app::installer::folder_rules::FolderPlaces;
    use crate::app::installer::module_run::{ModuleRun, ModuleWish, RunPrograms};
    use crate::app::installer::payload::PayloadProgram;
    use crate::config::{HEXPICK_PROGRAM, InstallRecord, ProgramRecord};
    use crate::ui::{InstallerFlow, ModuleOffer};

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
        let removed = ModuleRun { module: &HEXPICK_PROGRAM, program: Some(&HEXPICK), installed: true, wish: ModuleWish::Remove };
        let run = RunPrograms { hexway: &HEXWAY, modules: vec![removed], delete_history: false };
        let under_way = run_record(&facts, &run, &Answers::default(), &RecordLinks::default(), true);
        assert_eq!(tokens(&under_way), ["hexway", "hexpick", "hexsnap"], "a run that dies leaves it known");
        assert_eq!(under_way.installing.as_deref(), Some("1.2.0"));
        let done = run_record(&facts, &run, &Answers::default(), &RecordLinks::default(), false);
        assert_eq!(tokens(&done), ["hexway", "hexsnap"], "a program this Setup does not carry stays");
        let placed = ModuleRun { wish: ModuleWish::Place, ..removed };
        let kept = run_record(&facts, &RunPrograms { hexway: &HEXWAY, modules: vec![placed], ..run }, &Answers::default(), &RecordLinks::default(), false);
        assert_eq!(tokens(&kept), ["hexway", "hexpick", "hexsnap"]);
        assert_eq!(kept.programs[1].version, "1.2.0");
    }

    #[test]
    fn a_finished_run_names_the_modules_put_before_the_person_and_an_older_version_none() {
        let setting = SetupPlaces { default_folder: r"C:\Scratch\Hexway".into(), places: FolderPlaces::default() };
        let mut facts = damaged(&setting);
        let row = |token| ModuleOffer { token, name: token, size: None, installed: false, offered: false, asks_again: false, used_here: false };
        facts.shown.modules = vec![row("hexpick"), row("hexsnap")];
        let run = RunPrograms::hexway_alone(&HEXWAY);
        let offered = |facts: &_, under_way| run_record(facts, &run, &Answers::default(), &RecordLinks::default(), under_way).modules_offered;
        assert!(offered(&facts, true).is_empty(), "a run that dies offered nothing");
        assert_eq!(offered(&facts, false), ["hexpick", "hexsnap"]);
        // An update over a record that names none goes through the page.
        facts.record = Some(InstallRecord { version: "1.3.2".to_owned(), ..InstallRecord::default() });
        for flow in [InstallerFlow::Update, InstallerFlow::Repair] {
            facts.flow = flow;
            assert!(offered(&facts, true).is_empty(), "{flow:?} that dies");
            assert_eq!(offered(&facts, false), ["hexpick", "hexsnap"], "{flow:?}");
        }
        // A later module joins the ones named, one no longer carried included.
        let named = vec!["hexsnap".to_owned(), "gone".to_owned()];
        facts.record = Some(InstallRecord { modules_offered: named.clone(), ..InstallRecord::default() });
        assert_eq!(offered(&facts, true), named);
        assert_eq!(offered(&facts, false), ["hexsnap", "gone", "hexpick"]);
        facts.flow = InstallerFlow::Older;
        assert_eq!(offered(&facts, false), named, "an older version shows no page");
    }

    #[test]
    fn an_answer_on_updates_is_kept_once_the_run_is_done_and_no_answer_keeps_the_one_before() {
        let setting = SetupPlaces { default_folder: r"C:\Scratch\Hexway".into(), places: FolderPlaces::default() };
        let mut facts = damaged(&setting);
        let run = RunPrograms::hexway_alone(&HEXWAY);
        let kept = |facts: &_, look_for_updates, under_way| {
            let answers = Answers { look_for_updates, ..Answers::default() };
            run_record(facts, &run, &answers, &RecordLinks::default(), under_way).look_for_updates
        };
        assert_eq!(kept(&facts, Some(true), true), None, "a run that dies asks again");
        assert_eq!([Some(true), Some(false), None].map(|answer| kept(&facts, answer, false)), [Some(true), Some(false), None]);
        facts.flow = InstallerFlow::Update;
        facts.record = Some(InstallRecord { look_for_updates: Some(false), ..InstallRecord::default() });
        assert_eq!(kept(&facts, None, false), Some(false), "not asked again");
    }
}
