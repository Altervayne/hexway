//! The lines that open Setup's report, before its first page: whether the
//! program it carries is whole, whether it runs elevated, the flow over what
//! is installed, the folder and the hint that named it, the running Hexways
//! and Start with Windows. The same version from another build names both
//! programs' SHA-256 in full and in upper case, the one place a fingerprint
//! helps: it reads as `Get-FileHash` on `hexway.exe` and `SHA256SUMS.txt`
//! write it. English only, as every line
//! of the report.

// -- Crate Imports --
use super::facts::SetupFacts;
use super::install_search::{Found, Hint};
use super::payload::PayloadProgram;

/// The summary of `facts`, found for `payload` (`None` when the program it
/// carries is damaged) after the search found `found`.
pub(super) fn facts_summary(facts: &SetupFacts, payload: Option<&PayloadProgram>, found: &Found) -> Vec<String> {
    let mut lines = Vec::new();
    let recorded = facts.record.as_ref().and_then(|record| record.programs.iter().find(|program| program.token == "hexway"));
    if let (true, Some(recorded), Some(payload)) = (facts.shown.other_build, recorded, payload) {
        lines.push(format!(
            "hexway: the same version, another build: installed {}, this Setup's {}",
            recorded.sha256.to_uppercase(),
            payload.sha256.to_uppercase()
        ));
    }
    let whole = if payload.is_some() { "whole" } else { "damaged" };
    lines.push(format!("hexway: the program carried: {whole}"));
    lines.push(format!("hexway: elevated: {}", if facts.shown.elevated { "yes" } else { "no" }));
    if payload.is_none() {
        return lines;
    }
    let installed = facts.shown.installed.as_deref().unwrap_or("none");
    lines.push(format!("hexway: flow {:?}, installed {installed}", facts.flow));
    if let Some(kept) = &facts.shown.way_back {
        lines.push(format!("hexway: {installed} has not proved itself since its update, and {kept} can be put back"));
    }
    let folder = facts.folder.display();
    lines.push(match found {
        Found::Install(_, Hint::AppsEntry) => format!("hexway: folder {folder}, found through the Installed apps entry"),
        Found::Install(_, Hint::RunningHexway) => format!("hexway: folder {folder}, found through a running Hexway"),
        Found::Install(_, Hint::StartWithWindows) => format!("hexway: folder {folder}, found through Start with Windows"),
        Found::Install(_, Hint::StartMenu) => format!("hexway: folder {folder}, found through the Start menu entry"),
        Found::Install(_, Hint::DefaultFolder) => format!("hexway: folder {folder}, found in the default folder"),
        Found::Unreachable(install) => {
            format!("hexway: folder {folder}, the install in {} cannot be reached", install.display())
        }
        Found::Nothing => format!("hexway: folder {folder}, no install found"),
    });
    let running: Vec<String> = facts.running_programs.iter().map(|program| program.display().to_string()).collect();
    lines.push(match running.as_slice() {
        [] => "hexway: running Hexways: none".to_owned(),
        _ => format!("hexway: running Hexways: {}", running.join("; ")),
    });
    if !facts.running_modules.is_empty() {
        let modules: Vec<String> = facts.running_modules.iter().map(|program| program.display().to_string()).collect();
        lines.push(format!("hexway: running modules: {}", modules.join("; ")));
    }
    let sign_in = &facts.sign_in;
    lines.push(match (&sign_in.run, sign_in.run_turned_off) {
        (Some(run), true) => format!("hexway: Start with Windows, the Run value: {run} (turned off in Task Manager)"),
        (Some(run), false) => format!("hexway: Start with Windows, the Run value: {run}"),
        (None, _) => "hexway: Start with Windows, the Run value: none".to_owned(),
    });
    lines.push(match &sign_in.task {
        Some(task) if !task.enabled => format!(
            "hexway: Start with Windows, the sign-in task: {} {} (turned off in Task Scheduler)",
            task.command, task.arguments
        ),
        Some(task) => format!("hexway: Start with Windows, the sign-in task: {} {}", task.command, task.arguments),
        None => "hexway: Start with Windows, the sign-in task: none".to_owned(),
    });
    lines
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::facts_summary;
    use crate::app::installer::facts::{SetupPlaces, damaged};
    use crate::app::installer::folder_rules::FolderPlaces;
    use crate::app::installer::install_search::{Found, Hint};
    use crate::app::installer::payload::PayloadProgram;
    use crate::app::start_with_windows::SignInReadings;
    use crate::app::start_with_windows::sign_in_harness::task_for;
    use crate::config::{InstallRecord, ProgramRecord};
    use crate::ui::InstallerFlow;
    use std::path::PathBuf;

    #[test]
    fn the_summary_names_what_setup_found_and_both_builds_of_one_version() {
        let setting = SetupPlaces { default_folder: PathBuf::from(r"D:\Jeux et Apps\Hexway"), places: FolderPlaces::default() };
        let mut facts = damaged(&setting);
        assert_eq!(
            facts_summary(&facts, None, &Found::Nothing),
            ["hexway: the program carried: damaged", "hexway: elevated: no"]
        );
        let payload = PayloadProgram { name: "hexway.exe", bytes: b"x", sha256: "c0ffee", version: "1.0.0" };
        let recorded = ProgramRecord { token: "hexway".to_owned(), sha256: "beef01".to_owned(), ..ProgramRecord::default() };
        facts.record = Some(InstallRecord { programs: vec![recorded], ..InstallRecord::default() });
        facts.flow = InstallerFlow::Update;
        facts.shown.installed = Some("1.0.0".to_owned());
        facts.shown.other_build = true;
        facts.running_programs = vec![PathBuf::from(r"D:\Jeux et Apps\Hexway\hexway.exe")];
        facts.sign_in.run = Some(r#""D:\Jeux et Apps\Hexway\hexway.exe""#.to_owned());
        facts.sign_in.run_turned_off = true;
        let mut task = task_for(r"D:\Jeux et Apps\Hexway\hexway.exe");
        task.enabled = false;
        facts.sign_in.task = Some(task);
        let found = Found::Install(setting.default_folder.clone(), Hint::RunningHexway);
        assert_eq!(
            facts_summary(&facts, Some(&payload), &found),
            [
                "hexway: the same version, another build: installed BEEF01, this Setup's C0FFEE",
                "hexway: the program carried: whole",
                "hexway: elevated: no",
                "hexway: flow Update, installed 1.0.0",
                r"hexway: folder D:\Jeux et Apps\Hexway, found through a running Hexway",
                r"hexway: running Hexways: D:\Jeux et Apps\Hexway\hexway.exe",
                r#"hexway: Start with Windows, the Run value: "D:\Jeux et Apps\Hexway\hexway.exe" (turned off in Task Manager)"#,
                r#"hexway: Start with Windows, the sign-in task: "D:\Jeux et Apps\Hexway\hexway.exe" --sign-in (turned off in Task Scheduler)"#,
            ]
        );
        facts.shown.other_build = false;
        facts.sign_in = SignInReadings::default();
        facts.running_programs.clear();
        let lines = facts_summary(&facts, Some(&payload), &Found::Nothing);
        assert_eq!(lines[0], "hexway: the program carried: whole", "no build line without another build");
        assert!(lines.contains(&r"hexway: folder D:\Jeux et Apps\Hexway, no install found".to_owned()));
        let none = ["Run value: none", "sign-in task: none"].map(|line| format!("hexway: Start with Windows, the {line}"));
        assert!(lines.ends_with(&["hexway: running Hexways: none".to_owned(), none[0].clone(), none[1].clone()]));
    }
}
