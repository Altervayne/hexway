//! Running the uninstaller in this process. It acts only when its own program
//! sits in the known install folder, so a portable or development copy never
//! uninstalls anything; it leaves that folder as its working folder and
//! holds the setup lock for its whole run. `--uninstall` opens the window
//! that asks first; a second one brings the first forward. `--uninstall
//! --quiet` keeps the settings and shows nothing: it leaves a short report in
//! `%TEMP%`, and a stop also a failing exit code. A copy that is not the
//! installed one changes nothing and says so in the report.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::OnceLock;

// -- Crate Imports --
use super::steps::{SettingsLeft, UninstallChoice, UninstallReport, UninstallStop, run_steps};
use super::system_hands::{SystemHands, is_link};
use super::window::uninstall_with_window;
use crate::app::takeover::Settled;
use crate::platform::{
    ComApartment, SetupLock, bring_installer_forward, enable_per_monitor_dpi_awareness, install_folder,
};

/// The report an uninstall leaves, in `%TEMP%`.
const REPORT_FILE_NAME: &str = "hexway-uninstall.txt";

/// `hexway.exe --uninstall`, quiet or not.
pub fn uninstall(quiet: bool) -> ExitCode {
    if quiet {
        let report = uninstall_this_copy(UninstallChoice::KeepSettings);
        leave_report(&report_lines(&report));
        return if report.stopped.is_none() { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    let Some((own_program, folder)) = installed_copy() else {
        leave_report(&report_lines(&UninstallReport::stopped_before(UninstallStop::NotInstalled)));
        return ExitCode::FAILURE;
    };
    leave_folder();
    let Some(_lock) = SetupLock::take() else {
        // Opened twice, from Installed apps or About: the one open comes
        // forward.
        bring_installer_forward();
        return ExitCode::SUCCESS;
    };
    if let Err(error) = enable_per_monitor_dpi_awareness() {
        eprintln!("hexway: the uninstaller cannot open its window: {error}");
        return ExitCode::FAILURE;
    }
    uninstall_with_window(own_program, folder)
}

/// Uninstall this copy of Hexway, the settings as `choice` says, when it is
/// the installed one.
pub fn uninstall_this_copy(choice: UninstallChoice) -> UninstallReport {
    let Some((own_program, folder)) = installed_copy() else {
        return UninstallReport::stopped_before(UninstallStop::NotInstalled);
    };
    leave_folder();
    let Some(_lock) = SetupLock::take() else {
        return UninstallReport::stopped_before(UninstallStop::SetupRunning);
    };
    // The Recycle Bin's file operation runs in an apartment.
    let _apartment = ComApartment::enter_single_threaded();
    run_steps(&mut SystemHands::new(folder, own_program), choice)
}

/// Whether this program is the copy Setup installed, read once: its place
/// does not change while it runs.
pub(in crate::app) fn is_installed_copy() -> bool {
    static INSTALLED: OnceLock<bool> = OnceLock::new();
    *INSTALLED.get_or_init(|| installed_copy().is_some())
}

/// The installed program, when this is it: what About's uninstall row
/// starts with `--uninstall`.
pub(in crate::app) fn installed_program() -> Option<PathBuf> {
    installed_copy().map(|(program, _)| program)
}

/// This program and the install folder it sits in, when it is the installed
/// copy.
fn installed_copy() -> Option<(PathBuf, PathBuf)> {
    std::env::current_exe()
        .ok()
        .zip(install_folder())
        .filter(|(program, folder)| is_inside(program, folder))
}

/// Leave the install folder as the working folder: no handle of this
/// process may keep the folder from going.
fn leave_folder() {
    let _ = std::env::set_current_dir(std::env::temp_dir());
}

/// Whether `program` sits directly in `folder`, both as the file system
/// resolves them. A folder that does not exist holds nothing, and one that
/// is a link or a junction is never taken for the install folder.
fn is_inside(program: &Path, folder: &Path) -> bool {
    if std::fs::symlink_metadata(folder).is_ok_and(|metadata| is_link(&metadata)) {
        return false;
    }
    let resolved = |path: &Path| std::fs::canonicalize(path).ok().map(|path| path.to_string_lossy().to_lowercase());
    match (program.parent().and_then(resolved), resolved(folder)) {
        (Some(parent), Some(folder)) => parent == folder,
        _ => false,
    }
}

/// What an uninstall says, one diagnostic line a fact.
pub(super) fn report_lines(report: &UninstallReport) -> Vec<String> {
    let mut lines = vec![match &report.stopped {
        None => "hexway: Hexway is uninstalled".to_owned(),
        Some(UninstallStop::NotInstalled) => "hexway: not uninstalled: this copy is not the installed one".to_owned(),
        Some(UninstallStop::SetupRunning) => {
            "hexway: not uninstalled: another setup or uninstaller is running".to_owned()
        }
        Some(UninstallStop::HexwayUnwatched) => {
            "hexway: not uninstalled: a running Hexway cannot be watched closing, so none was asked to".to_owned()
        }
        Some(UninstallStop::HexwayRunning) => {
            "hexway: not uninstalled: Hexway did not close, and nothing was changed".to_owned()
        }
        Some(UninstallStop::HolderRuns) => {
            "hexway: not uninstalled: a Hexway still holds the Windows taskbar, and nothing was changed".to_owned()
        }
        Some(UninstallStop::Failed { step, reason }) => {
            format!("hexway: not fully uninstalled ({step:?}): {reason}; run the uninstaller again")
        }
    }];
    if report.taskbar == Some(Settled::Restored { checked: false }) {
        lines.push("hexway: the Windows taskbar is back, but its auto-hide was not put back".to_owned());
    }
    if let Some(command) = &report.other_sign_in {
        lines.push(format!("hexway: Start with Windows runs another program and was left as it is: {command}"));
    }
    if let SettingsLeft::NotRecycled(folders) = &report.settings {
        lines.extend(folders.iter().map(|folder| {
            format!("hexway: the settings could not go to the Recycle Bin, so they stay: {}", folder.display())
        }));
    }
    lines.extend(
        report
            .refused_names
            .iter()
            .map(|name| format!("hexway: install.ini names {name}, not a file of its folder; it was left alone")),
    );
    lines.extend(report.links_left.iter().map(|link| {
        format!("hexway: a link in the install folder was left as it is, never followed: {}", link.display())
    }));
    if let Some(folder) = &report.folder_left {
        lines.push(format!("hexway: the install folder stays: {}", folder.display()));
    }
    lines
}

/// Say `lines` on the error stream and leave them in the report file in
/// `%TEMP%`, best effort: a release build has no console.
pub(super) fn leave_report(lines: &[String]) {
    for line in lines {
        eprintln!("{line}");
    }
    let path = std::env::temp_dir().join(REPORT_FILE_NAME);
    let contents: String = lines.iter().map(|line| format!("{line}\r\n")).collect();
    if let Err(error) = std::fs::write(&path, contents) {
        eprintln!("hexway: the uninstall report could not be written to {}: {error}", path.display());
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{is_inside, report_lines};
    use crate::app::takeover::Settled;
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::app::uninstall::steps::{SettingsLeft, UninstallReport, UninstallStep, UninstallStop};
    use std::path::PathBuf;

    #[test]
    fn only_a_program_directly_in_an_existing_plain_folder_is_inside_it() {
        let scratch = ScratchFolder::new("inside");
        let folder = scratch.path.join("Hexway");
        std::fs::create_dir_all(folder.join("sub")).expect("scratch");
        let upper = PathBuf::from(folder.to_string_lossy().to_uppercase());
        assert!(is_inside(&folder.join("hexway.exe"), &folder));
        assert!(is_inside(&folder.join("hexway.exe"), &upper), "any case");
        assert!(is_inside(&folder.join(r"sub\..\hexway.exe"), &folder), "as the file system resolves it");
        assert!(!is_inside(&folder.join(r"sub\hexway.exe"), &folder), "directly in it");
        assert!(!is_inside(&folder.join("hexway.exe"), &folder.join("missing")));
        assert!(!is_inside(&std::env::current_exe().expect("own"), &folder), "a development copy");
        let link = scratch.path.join("Linked");
        scratch.junction(&link, &folder);
        assert!(!is_inside(&link.join("hexway.exe"), &link), "an install folder that is a junction");
        assert!(!is_inside(&folder.join("hexway.exe"), &link));
    }

    #[test]
    fn a_stopped_uninstall_says_why_and_names_what_stays() {
        let report = UninstallReport {
            stopped: Some(UninstallStop::Failed { step: UninstallStep::AppsEntry, reason: "denied".to_owned() }),
            taskbar: Some(Settled::Restored { checked: false }),
            other_sign_in: Some(r#""F:\Dev\hexway.exe""#.to_owned()),
            settings: SettingsLeft::NotRecycled(vec![PathBuf::from(r"\server\profile\Hexway")]),
            refused_names: vec![r"..\evil.exe".to_owned()],
            links_left: vec![PathBuf::from(r"C:\Programs\Hexway\.incoming")],
            folder_left: Some(PathBuf::from(r"C:\Programs\Hexway")),
        };
        let lines = report_lines(&report);
        assert_eq!(lines.len(), 7);
        assert!(lines[0].contains("AppsEntry") && lines[0].contains("again"), "{lines:?}");
        assert!(lines.iter().any(|line| line.contains(r"\server\profile\Hexway")));
        assert!(lines.iter().any(|line| line.contains(".incoming") && line.contains("never followed")));
        assert!(lines.iter().all(|line| line.is_ascii() && line.starts_with("hexway: ")));
    }

    #[test]
    fn a_finished_uninstall_still_names_what_it_left() {
        let report = UninstallReport {
            other_sign_in: Some(r#""F:\Dev\hexway.exe""#.to_owned()),
            refused_names: vec![r"..\evil.exe".to_owned()],
            folder_left: Some(PathBuf::from(r"C:\Programs\Hexway")),
            ..UninstallReport::default()
        };
        let lines = report_lines(&report);
        assert_eq!(lines[0], "hexway: Hexway is uninstalled");
        assert_eq!(lines.len(), 4, "{lines:?}");
        let unwatched = report_lines(&UninstallReport::stopped_before(UninstallStop::HexwayUnwatched));
        assert!(unwatched[0].contains("cannot be watched closing"), "{unwatched:?}");
    }
}
