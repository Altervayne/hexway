//! A finished recording's rename: every name taken keeps the partial and
//! touches no other file, and a partial another program lets go of while
//! the rename is being retried still gets its real name. Only scratch
//! folders are touched.

// -- Std Imports --
use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::time::Duration;

// -- Crate Imports --
use super::RecordingCause;
use super::record_file::{rename_finished, rename_finished_pausing};
use crate::config::scratch::ScratchDirectory;

const STEM: &str = "Screen Recording 2026-11-04 145203";

#[test]
fn when_every_name_is_taken_the_partial_is_kept_and_nothing_is_replaced() {
    let scratch = ScratchDirectory::new("record_file_all_taken");
    for number in ["", " (2)", " (3)"] {
        scratch.write(&format!("{STEM}{number}.mp4"), b"kept");
    }
    let partial = scratch.write(&format!("{STEM}.hexsnap-recording"), b"video");
    assert_eq!(rename_finished(&partial, &scratch.path, STEM, 3), Err(RecordingCause::NamesTaken));
    assert_eq!(std::fs::read(&partial).unwrap(), b"video");
    for number in ["", " (2)", " (3)"] {
        assert_eq!(std::fs::read(scratch.path.join(format!("{STEM}{number}.mp4"))).unwrap(), b"kept");
    }
}

#[test]
fn a_partial_let_go_of_during_the_retries_gets_its_real_name() {
    let scratch = ScratchDirectory::new("record_file_released");
    let partial = scratch.write(&format!("{STEM}.hexsnap-recording"), b"video");
    let mut held = Some(File::options().read(true).share_mode(0).open(&partial).expect("held without sharing"));
    let mut pauses = 0;
    let renamed = rename_finished_pausing(&partial, &scratch.path, STEM, 3, &mut || {
        pauses += 1;
        if held.take().is_none() {
            // Something else on the PC looks at the new file.
            std::thread::sleep(Duration::from_millis(200));
        }
    });
    assert!(pauses > 0, "it was held at first");
    assert_eq!(renamed, Ok(scratch.path.join(format!("{STEM}.mp4"))));
    assert!(!partial.exists());
}
