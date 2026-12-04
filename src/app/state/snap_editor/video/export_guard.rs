//! An export that panics on its thread still ends: the work is run under a
//! guard that turns the panic into a failed outcome and takes the partial
//! file away, so the window never waits under the scrim for an outcome that
//! cannot come.

// -- Std Imports --
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

// -- Crate Imports --
use super::export_worker::{ExportFailure, ExportOutcome};

/// What `work` came to, or a failed outcome when it panicked, in which case
/// `partial` is deleted.
pub(super) fn guarded(partial: &Path, work: impl FnOnce() -> ExportOutcome) -> ExportOutcome {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| {
        eprintln!("hexway: the export's thread panicked, so it wrote nothing");
        if let Err(error) = std::fs::remove_file(partial)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            eprintln!("hexway: an export's partial file could not be removed ({error})");
        }
        ExportOutcome::Failed(ExportFailure::Panicked)
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::guarded;
    use crate::app::state::snap_editor::video::export_worker::{ExportFailure, ExportOutcome};
    use crate::config::scratch::ScratchDirectory;

    #[test]
    fn a_job_whose_thread_panics_lands_as_failed_and_leaves_no_partial() {
        let scratch = ScratchDirectory::new("video_export_panic");
        let partial = scratch.write("Clip.hexsnap-export", b"half an export");
        let path = partial.clone();
        let worker = std::thread::spawn(move || guarded(&path, || panic!("a worker that breaks")));
        let outcome = worker.join().expect("the guard holds the panic");
        assert_eq!(outcome, ExportOutcome::Failed(ExportFailure::Panicked));
        assert!(!partial.exists(), "no partial is left");
    }

    #[test]
    fn work_that_ends_is_left_as_it_came() {
        let scratch = ScratchDirectory::new("video_export_no_panic");
        let outcome = guarded(&scratch.path.join("none"), || ExportOutcome::Cancelled);
        assert_eq!(outcome, ExportOutcome::Cancelled);
    }
}
