//! Running the uninstaller in this process. It acts only when its own
//! program's folder is the install, its record naming that very folder, so a
//! portable, development, copied or moved copy never uninstalls anything; it
//! leaves that folder as its working folder and holds the setup lock for its
//! whole run. `--uninstall` opens the window
//! that asks first; a second one brings the first forward. `--uninstall
//! --quiet` keeps the settings and shows nothing: it leaves a short report in
//! `%TEMP%`, and a stop also a failing exit code; a taskbar Windows does not
//! confirm back is waited for twice, then no longer stops it. A copy that is not the
//! installed one changes nothing and says so in the report.

// -- Std Imports --
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::OnceLock;

// -- Crate Imports --
use super::steps::{SettingsLeft, UninstallChoice, UninstallReport, UninstallStop, run_steps_unasked};
use super::system_hands::SystemHands;
use super::window::uninstall_with_window;
use crate::app::install_folder::{resolved_folder, trusted_record};
use crate::app::takeover::Settled;
use crate::config::InstallRecord;
use crate::platform::{ComApartment, SetupLock, bring_installer_forward, enable_per_monitor_dpi_awareness};
use crate::ui::Busy;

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
    run_steps_unasked(&mut SystemHands::new(folder, own_program), choice)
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

/// The record of the install this program belongs to, when it is the
/// installed copy: what the carried language is read from.
pub(in crate::app) fn installed_record() -> Option<InstallRecord> {
    let program = std::env::current_exe().ok()?;
    trusted_record(program.parent()?)
}

/// This program and the install folder it sits in, resolved, when it is the
/// installed copy.
fn installed_copy() -> Option<(PathBuf, PathBuf)> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent()?;
    trusted_record(folder)?;
    let folder = resolved_folder(folder)?;
    Some((program, folder))
}

/// Leave the install folder as the working folder: no handle of this
/// process may keep the folder from going.
fn leave_folder() {
    let _ = std::env::set_current_dir(std::env::temp_dir());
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
        Some(UninstallStop::Unsaved(Busy::Recording)) => {
            "hexway: not uninstalled: Hexsnap is recording, and nothing was changed".to_owned()
        }
        Some(UninstallStop::Unsaved(Busy::Exporting)) => {
            "hexway: not uninstalled: Hexsnap is exporting a video, and nothing was changed".to_owned()
        }
        Some(UninstallStop::Unsaved(_)) => {
            "hexway: not uninstalled: the Hexsnap editor holds changes not saved, and nothing was changed".to_owned()
        }
        Some(UninstallStop::HexwayRunning) => {
            "hexway: not uninstalled: Hexway did not close, and nothing was changed".to_owned()
        }
        Some(UninstallStop::HolderRuns) => {
            "hexway: not uninstalled: a Hexway still holds the Windows taskbar, and nothing was changed".to_owned()
        }
        Some(UninstallStop::TaskbarBusy) => "hexway: not uninstalled: another Hexway task is putting the Windows \
             taskbar back, and nothing was changed; run the uninstaller again in a moment"
            .to_owned(),
        Some(UninstallStop::TaskbarUnchecked) => "hexway: not uninstalled: Windows has not put its taskbar's auto-hide \
             setting back yet, and nothing was removed; run the uninstaller again in a moment"
            .to_owned(),
        Some(UninstallStop::Failed { step, reason }) => {
            format!("hexway: not fully uninstalled ({step:?}): {reason}; run the uninstaller again")
        }
    }];
    if report.taskbar == Some(Settled::Restored { checked: false }) {
        lines.push("hexway: the Windows taskbar is back, but its auto-hide was not put back".to_owned());
    }
    if report.taskbar == Some(Settled::LockHeld) && report.stopped.is_none() {
        lines.push("hexway: another Hexway task was still putting the Windows taskbar back, so its auto-hide was not checked".to_owned());
    }
    if let Some(command) = &report.other_sign_in {
        lines.push(format!("hexway: Start with Windows runs another program and was left as it is: {command}"));
    }
    if let Some(reason) = &report.sign_in_unchecked {
        lines.push(format!("hexway: the sign-in task could not be checked and may remain: {reason}"));
    }
    if let Some(reason) = report.recording_on.as_ref().filter(|_| report.still_recording()) {
        lines.push(format!("hexway: Hexboard's recording could not be turned off in its settings: {reason}"));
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
    if report.folder_scheduled {
        lines.push("hexway: the install folder is scheduled to go once this uninstaller has ended".to_owned());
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
    use super::{installed_copy, report_lines};
    use crate::app::takeover::Settled;
    use crate::app::uninstall::steps::{
        DataFolder, SettingsLeft, UninstallChoice, UninstallReport, UninstallStep, UninstallStop, run_steps,
    };
    use crate::app::uninstall::steps_tests::Recorder;
    use crate::app::uninstall::taskbar_stops::TaskbarNotBack;
    use std::path::PathBuf;

    #[test]
    fn a_development_copy_is_not_the_installed_one() {
        assert_eq!(installed_copy(), None, "the test program's folder holds no record naming it");
    }

    #[test]
    fn a_stopped_uninstall_says_why_and_names_what_stays() {
        let report = UninstallReport {
            stopped: Some(UninstallStop::Failed { step: UninstallStep::AppsEntry, reason: "denied".to_owned() }),
            taskbar: Some(Settled::Restored { checked: false }),
            other_sign_in: Some(r#""F:\Dev\hexway.exe""#.to_owned()),
            sign_in_unchecked: None,
            recording_on: Some("read only".to_owned()),
            settings: SettingsLeft::NotRecycled(vec![PathBuf::from(r"\server\profile\Hexway")]),
            refused_names: vec![r"..\evil.exe".to_owned()],
            links_left: vec![PathBuf::from(r"C:\Programs\Hexway\.incoming")],
            folder_left: Some(PathBuf::from(r"C:\Programs\Hexway")),
            folder_scheduled: false,
        };
        let lines = report_lines(&report);
        assert_eq!(lines.len(), 8);
        assert!(lines.iter().any(|line| line.contains("Hexboard's recording") && line.contains("read only")));
        let recycled = report_lines(&UninstallReport { settings: SettingsLeft::Recycled, ..report });
        assert!(!recycled.iter().any(|line| line.contains("recording")), "the yes went with them");
        assert!(lines[0].contains("AppsEntry") && lines[0].contains("again"), "{lines:?}");
        assert!(lines.iter().any(|line| line.contains(r"\server\profile\Hexway")));
        assert!(lines.iter().any(|line| line.contains(".incoming") && line.contains("never followed")));
        assert!(lines.iter().all(|line| line.is_ascii() && line.starts_with("hexway: ")));
    }

    #[test]
    fn an_uninstall_stopped_by_another_task_on_the_taskbar_says_so_and_to_run_it_again() {
        let lines = report_lines(&UninstallReport::stopped_before(UninstallStop::TaskbarBusy));
        assert_eq!(
            lines,
            ["hexway: not uninstalled: another Hexway task is putting the Windows taskbar back, and nothing was \
              changed; run the uninstaller again in a moment"]
        );
        let unchecked = report_lines(&UninstallReport::stopped_before(UninstallStop::TaskbarUnchecked));
        assert!(unchecked[0].contains("auto-hide") && unchecked[0].contains("again"), "{unchecked:?}");
    }

    #[test]
    fn an_uninstall_that_went_on_past_the_taskbar_says_its_auto_hide_was_not_put_back() {
        for (settled, said) in [
            (Settled::Restored { checked: false }, "hexway: the Windows taskbar is back, but its auto-hide was not put back"),
            (Settled::LockHeld, "hexway: another Hexway task was still putting the Windows taskbar back, so its auto-hide was not checked"),
        ] {
            let lines = report_lines(&UninstallReport { taskbar: Some(settled), ..UninstallReport::default() });
            assert_eq!(lines, ["hexway: Hexway is uninstalled", said]);
        }
    }

    #[test]
    fn a_recording_that_cannot_be_turned_off_stops_nothing_and_is_said_while_its_settings_stay() {
        let run = |choice, refuses| {
            let mut hands = Recorder { fails_on: Some("forget recording"), refuses, ..Recorder::default() };
            run_steps(&mut hands, choice, TaskbarNotBack::Stops)
        };
        let kept = run(UninstallChoice::KeepSettings, Vec::new());
        assert_eq!((kept.stopped.as_ref(), kept.recording_on.as_deref(), kept.still_recording()), (None, Some("refused"), true));
        assert!(!run(UninstallChoice::RemoveSettings, Vec::new()).still_recording(), "the yes went with them");
        assert!(run(UninstallChoice::RemoveSettings, vec![DataFolder::Roaming]).still_recording());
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
        let scheduled = report_lines(&UninstallReport { folder_scheduled: true, ..UninstallReport::default() });
        assert!(scheduled[1].contains("scheduled"), "{scheduled:?}");
        let unchecked = UninstallReport { sign_in_unchecked: Some("refused".to_owned()), ..UninstallReport::default() };
        let lines = report_lines(&unchecked);
        assert_eq!(lines, ["hexway: Hexway is uninstalled", "hexway: the sign-in task could not be checked and may remain: refused"]);
    }
}
