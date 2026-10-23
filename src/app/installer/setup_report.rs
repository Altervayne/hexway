//! Setup's report, left in `%TEMP%\hexway-setup.txt` as the uninstaller
//! leaves its own: what Setup found before its first page, why it refused
//! when it did, then for each run what it is, each step it reaches, each
//! failure with what Windows said of it, and how it ended. The file is
//! written whole again with every line, so a run that dies leaves its last
//! step behind; each Setup begins a new one and keeps the one before as
//! `hexway-setup.previous.txt`. An elevated Setup, which only refuses, keeps
//! a report of its own. Each line opens with `hexway: `,
//! as the error stream's do. The window and the worker share one report.
//! Best effort: a report that cannot be written never stops the run.

// -- Std Imports --
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// The report's file name, in the temp folder, and an elevated Setup's,
/// which never writes over the report of a Setup run as the person.
pub(super) const REPORT_FILE_NAME: &str = "hexway-setup.txt";
pub(super) const ELEVATED_REPORT_FILE_NAME: &str = "hexway-setup-elevated.txt";

/// One Setup's report; a clone writes to the same one.
#[derive(Clone, Debug)]
pub(super) struct SetupReport {
    path: PathBuf,
    lines: Arc<Mutex<Vec<String>>>,
}

impl SetupReport {
    /// A report in `temp` under the usual name that opens with `first`.
    #[cfg(test)]
    pub(super) fn new(temp: &Path, first: String) -> SetupReport {
        SetupReport::in_file(temp, REPORT_FILE_NAME, first)
    }

    /// A report named `file_name` in `temp` that opens with `first`; nothing
    /// is written before the next line. The report a Setup before left there
    /// is kept beside it as the previous one, so a Setup run again after a
    /// failure never erases why it failed.
    pub(super) fn in_file(temp: &Path, file_name: &str, first: String) -> SetupReport {
        let path = temp.join(file_name);
        if path.is_file() {
            let _ = std::fs::rename(&path, temp.join(previous_name(file_name)));
        }
        SetupReport { path, lines: Arc::new(Mutex::new(vec![first])) }
    }

    /// Add `line`, say it on the error stream and write the report again.
    pub(super) fn note(&self, line: String) {
        eprintln!("{line}");
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        lines.push(line);
        let contents: String = lines.iter().map(|line| format!("{line}\r\n")).collect();
        if let Err(error) = std::fs::write(&self.path, contents) {
            eprintln!("hexway: Setup's report could not be written to {}: {error}", self.path.display());
        }
    }

    /// Note how `what` went, its error when it failed, and hand `result` on.
    pub(super) fn checked<T, E: Display>(&self, what: &str, result: Result<T, E>) -> Result<T, E> {
        match &result {
            Ok(_) => self.note(format!("{what}: done")),
            Err(error) => self.note(format!("{what}: failed: {error}")),
        }
        result
    }
}

/// The name the report `file_name` is kept under once a new one begins:
/// `hexway-setup.previous.txt`.
fn previous_name(file_name: &str) -> String {
    match file_name.rsplit_once('.') {
        Some((stem, extension)) => format!("{stem}.previous.{extension}"),
        None => format!("{file_name}.previous"),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ELEVATED_REPORT_FILE_NAME, REPORT_FILE_NAME, SetupReport, previous_name};
    use crate::app::uninstall::scratch_harness::ScratchFolder;

    #[test]
    fn a_new_setup_keeps_the_report_before_it_as_the_previous_one() {
        assert_eq!(previous_name(REPORT_FILE_NAME), "hexway-setup.previous.txt");
        assert_eq!(previous_name(ELEVATED_REPORT_FILE_NAME), "hexway-setup-elevated.previous.txt");
        assert_eq!(previous_name("report"), "report.previous");
        let scratch = ScratchFolder::new("setup_report_previous");
        SetupReport::new(&scratch.path, "hexway: Setup".to_owned()).note("hexway: the run failed".to_owned());
        SetupReport::new(&scratch.path, "hexway: Setup".to_owned()).note("hexway: tried again".to_owned());
        let previous = std::fs::read_to_string(scratch.path.join("hexway-setup.previous.txt")).expect("kept");
        assert_eq!(previous, "hexway: Setup\r\nhexway: the run failed\r\n");
        let current = std::fs::read_to_string(scratch.path.join(REPORT_FILE_NAME)).expect("written");
        assert_eq!(current, "hexway: Setup\r\nhexway: tried again\r\n");
        let elevated = SetupReport::in_file(&scratch.path, ELEVATED_REPORT_FILE_NAME, "hexway: Setup".to_owned());
        elevated.note("hexway: Setup refuses: it runs as administrator".to_owned());
        let untouched = std::fs::read_to_string(scratch.path.join(REPORT_FILE_NAME)).expect("written");
        assert_eq!(untouched, current, "an elevated Setup writes its own file");
    }

    #[test]
    fn every_line_is_written_at_once_into_one_report_and_a_failure_keeps_its_reason() {
        let scratch = ScratchFolder::new("setup_report");
        let report = SetupReport::new(&scratch.path, "hexway: Setup 1.0.0".to_owned());
        assert!(!scratch.path.join(REPORT_FILE_NAME).exists(), "nothing before the first step");
        report.note("hexway: step Check".to_owned());
        let denied = Err("Access is denied. (os error 5)".to_owned());
        let worker = report.clone();
        let failed: Result<(), String> = worker.checked("hexway: install.ini", denied);
        assert!(failed.is_err());
        let text = std::fs::read_to_string(scratch.path.join(REPORT_FILE_NAME)).expect("written");
        assert_eq!(
            text,
            "hexway: Setup 1.0.0\r\nhexway: step Check\r\nhexway: install.ini: failed: Access is denied. (os error 5)\r\n"
        );
    }
}
