//! Setup's report of a run, left in `%TEMP%\hexway-setup.txt` as the
//! uninstaller leaves its own: what the run is, each step it reaches, each
//! failure with what Windows said of it, and how it ended. The file is
//! written whole again with every line, so a run that dies leaves its last
//! step behind; each run begins a new one. Each line opens with `hexway: `,
//! as the error stream's do. Best effort: a report that cannot be written
//! never stops the run.

// -- Std Imports --
use std::fmt::Display;
use std::path::{Path, PathBuf};

/// The report's file name, in the temp folder.
pub(super) const REPORT_FILE_NAME: &str = "hexway-setup.txt";

/// One run's report.
pub(super) struct SetupReport {
    path: PathBuf,
    lines: Vec<String>,
}

impl SetupReport {
    /// A report in `temp` that opens with `first`; nothing is written before
    /// the next line.
    pub(super) fn new(temp: &Path, first: String) -> SetupReport {
        SetupReport { path: temp.join(REPORT_FILE_NAME), lines: vec![first] }
    }

    /// Add `line`, say it on the error stream and write the report again.
    pub(super) fn note(&mut self, line: String) {
        eprintln!("{line}");
        self.lines.push(line);
        let contents: String = self.lines.iter().map(|line| format!("{line}\r\n")).collect();
        if let Err(error) = std::fs::write(&self.path, contents) {
            eprintln!("hexway: Setup's report could not be written to {}: {error}", self.path.display());
        }
    }

    /// Note how `what` went, its error when it failed, and hand `result` on.
    pub(super) fn checked<T, E: Display>(&mut self, what: &str, result: Result<T, E>) -> Result<T, E> {
        match &result {
            Ok(_) => self.note(format!("{what}: done")),
            Err(error) => self.note(format!("{what}: failed: {error}")),
        }
        result
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{REPORT_FILE_NAME, SetupReport};
    use crate::app::uninstall::scratch_harness::ScratchFolder;

    #[test]
    fn every_line_is_written_at_once_and_a_failure_keeps_its_reason() {
        let scratch = ScratchFolder::new("setup_report");
        let mut report = SetupReport::new(&scratch.path, "hexway: Setup 1.0.0".to_owned());
        assert!(!scratch.path.join(REPORT_FILE_NAME).exists(), "nothing before the first step");
        report.note("hexway: step Check".to_owned());
        let denied = Err("Access is denied. (os error 5)".to_owned());
        let failed: Result<(), String> = report.checked("hexway: install.ini", denied);
        assert!(failed.is_err());
        let text = std::fs::read_to_string(scratch.path.join(REPORT_FILE_NAME)).expect("written");
        assert_eq!(
            text,
            "hexway: Setup 1.0.0\r\nhexway: step Check\r\nhexway: install.ini: failed: Access is denied. (os error 5)\r\n"
        );
    }
}
