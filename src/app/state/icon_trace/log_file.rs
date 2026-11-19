//! Where the icon trace goes and whether it runs. It is on when the
//! environment variable `HEXWAY_TRACE_ICONS` is `1`, or when a file named
//! `trace-icons` lies in `%LOCALAPPDATA%\Hexway`: the sign-in task starts
//! Hexway without the person's environment, so the file is the switch for a
//! start at sign-in. Each run starts the log over and keeps the run before
//! as `icon-trace.prev.log`. Lines are appended whole, and the log stops at
//! its cap with one last line saying so.

// -- Std Imports --
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The environment variable that turns the trace on when it is `1`.
pub(super) const SWITCH_VARIABLE: &str = "HEXWAY_TRACE_ICONS";
/// The file whose presence turns the trace on, in Hexway's local folder.
pub(super) const SWITCH_FILE: &str = "trace-icons";
/// The log's file name.
pub(super) const LOG_FILE: &str = "icon-trace.log";
/// The previous run's log.
pub(super) const PREVIOUS_FILE: &str = "icon-trace.prev.log";
/// The size past which the log takes no more lines, in bytes.
pub(super) const LOG_CAP: u64 = 1024 * 1024;
/// The last line of a log that reached its cap.
pub(super) const CAP_NOTICE: &str = "-- trace-stopped cap=1048576 --\r\n";

/// Hexway's folder under `%LOCALAPPDATA%`, or `None` when it is unset.
pub(super) fn trace_folder() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").filter(|value| !value.is_empty())?;
    Some(PathBuf::from(base).join("Hexway"))
}

/// Whether the trace runs: `variable` is the environment variable's value,
/// `switch_file` whether the switch file is there.
pub(super) fn is_on(variable: Option<&str>, switch_file: bool) -> bool {
    variable == Some("1") || switch_file
}

/// Whether the switch file lies in `folder`.
pub(super) fn switch_file_present(folder: &Path) -> bool {
    folder.join(SWITCH_FILE).is_file()
}

/// Start the log in `folder` over with `first_line`, keeping the log of the
/// run before as the previous one. Returns the bytes the new log holds.
pub(super) fn start_over(folder: &Path, first_line: &str) -> std::io::Result<u64> {
    std::fs::create_dir_all(folder)?;
    let path = folder.join(LOG_FILE);
    if path.is_file() {
        // A rename over the older copy replaces it; one that fails leaves the
        // log to be truncated below.
        let _ = std::fs::rename(&path, folder.join(PREVIOUS_FILE));
    }
    let text = format!("{first_line}\r\n");
    std::fs::write(&path, &text)?;
    Ok(text.len() as u64)
}

/// The text of the `lines` that fit under `cap` when `written` bytes are
/// already in the log, each ended as a line; once one does not fit, the
/// notice follows it, and the flag says the log is full.
pub(super) fn fit_to_cap(lines: &[String], written: u64, cap: u64) -> (String, bool) {
    let room = cap.saturating_sub(CAP_NOTICE.len() as u64);
    let mut text = String::new();
    let mut total = written;
    for line in lines {
        let cost = line.len() as u64 + 2;
        if total + cost > room {
            text.push_str(CAP_NOTICE);
            return (text, true);
        }
        text.push_str(line);
        text.push_str("\r\n");
        total += cost;
    }
    (text, false)
}

/// Append `text` to the file at `path`.
pub(super) fn append(path: &Path, text: &str) -> std::io::Result<()> {
    OpenOptions::new().append(true).open(path)?.write_all(text.as_bytes())
}
