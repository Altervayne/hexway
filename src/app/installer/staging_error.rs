//! Why a step of the staging failed, in the words Setup's report keeps: the
//! failure the run acts on, and its cause, what Windows said when it was
//! Windows. A file another program holds for a moment, as an antivirus
//! reading a new program does, is tried again before a failure is said.

// -- Std Imports --
use std::fmt::{self, Debug, Display, Formatter};
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

// -- Crate Imports --
use super::steps::{StageFailure, SwapFailure};

/// How often and how long a refused step is tried again.
const RENAME_TRIES: u32 = 10;
const RENAME_PAUSE: Duration = Duration::from_millis(300);
/// Windows' "disk full" errors.
const DISK_FULL: [i32; 2] = [112, 39];
/// Windows' errors for a file another program holds: a sharing violation, a
/// lock violation, and a file open as a mapped section.
const HELD: [i32; 3] = [32, 33, 1224];

/// A step that failed, and why.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct StagingError<F> {
    pub(super) failure: F,
    pub(super) cause: StagingCause,
}

/// Why a step failed.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum StagingCause {
    /// What Windows said.
    Windows(String),
    NoFolder,
    /// A staging folder is a link.
    Linked,
    Stopped,
    /// The staged program reads back as another: its hash, and the one it
    /// should have.
    ReadBack { found: String, wanted: String },
}

impl<F> StagingError<F> {
    pub(super) fn new(failure: F, cause: StagingCause) -> StagingError<F> {
        StagingError { failure, cause }
    }
}

impl<F: Debug> Display for StagingError<F> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: ", self.failure)?;
        match &self.cause {
            StagingCause::Windows(said) => write!(formatter, "{said}"),
            StagingCause::NoFolder => write!(formatter, "the install folder is not there"),
            StagingCause::Linked => write!(formatter, "a staging folder is a link"),
            StagingCause::Stopped => write!(formatter, "the person stopped it"),
            StagingCause::ReadBack { found, wanted } => write!(formatter, "it reads back as {found}, not {wanted}"),
        }
    }
}

/// `failure`, with what Windows said of the error that caused it.
pub(super) fn said_by_windows<F>(failure: F) -> impl FnOnce(std::io::Error) -> StagingError<F> {
    move |error| StagingError::new(failure, StagingCause::Windows(error.to_string()))
}

/// What a write's error means for the run.
pub(super) fn stage_failure(error: std::io::Error) -> StagingError<StageFailure> {
    let full = error.kind() == ErrorKind::StorageFull || error.raw_os_error().is_some_and(|code| DISK_FULL.contains(&code));
    said_by_windows(if full { StageFailure::DiskFull } else { StageFailure::Other })(error)
}

/// Read `path`, trying again for a moment while another program holds it.
pub(super) fn read_with_retries(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut tries = 0;
    loop {
        match std::fs::read(path) {
            Err(error) if tries < RENAME_TRIES && held(&error) => {
                tries += 1;
                std::thread::sleep(RENAME_PAUSE);
            }
            read => return read,
        }
    }
}

/// Rename `from` over `to`, trying again for a moment while another program
/// holds either.
pub(super) fn rename_with_retries(from: &Path, to: &Path) -> Result<(), StagingError<SwapFailure>> {
    retried(|| std::fs::rename(from, to))
}

/// Remove `path`, trying again for a moment while another program holds it.
pub(super) fn remove_with_retries(path: &Path) -> Result<(), StagingError<SwapFailure>> {
    retried(|| std::fs::remove_file(path))
}

/// `step`, tried again for a moment while another program holds a file.
fn retried(step: impl Fn() -> std::io::Result<()>) -> Result<(), StagingError<SwapFailure>> {
    let mut tries = 0;
    loop {
        match step() {
            Ok(()) => return Ok(()),
            Err(error) if held(&error) && tries < RENAME_TRIES => {
                tries += 1;
                std::thread::sleep(RENAME_PAUSE);
            }
            Err(error) if held(&error) => return Err(said_by_windows(SwapFailure::InUse)(error)),
            Err(error) => return Err(said_by_windows(SwapFailure::Other)(error)),
        }
    }
}

/// Whether `error` says another program holds the file: denied, a sharing
/// violation, a lock on part of it, or a mapping of it open.
fn held(error: &std::io::Error) -> bool {
    error.kind() == ErrorKind::PermissionDenied || error.raw_os_error().is_some_and(|code| HELD.contains(&code))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::held;
    use std::io::Error;

    #[test]
    fn a_file_another_program_holds_is_tried_again_and_other_errors_are_not() {
        for code in [5, 32, 33, 1224] {
            assert!(held(&Error::from_raw_os_error(code)), "error {code}");
        }
        for code in [2, 3, 112] {
            assert!(!held(&Error::from_raw_os_error(code)), "error {code}");
        }
    }
}
