//! Opening what a button names, a folder, a web page or a Windows settings
//! page, through the shell on a thread of its own: the shell can take its
//! time, and the window keeps drawing meanwhile. A target that does not open
//! is noted where the driver keeps its account of the run.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use crate::platform::{ComApartment, LaunchOutcome, LaunchRequest, launch};

/// Open `target` through the shell, off the window's thread; a failure goes
/// to `note`.
pub(in crate::app) fn open_outside(target: String, note: impl Fn(String) + Send + Sync + 'static) {
    let note = Arc::new(note);
    let on_thread = Arc::clone(&note);
    let opened = std::thread::Builder::new().name("installer-open".to_owned()).spawn(move || {
        let _apartment = ComApartment::enter_single_threaded();
        if let LaunchOutcome::Failed { .. } = launch(&LaunchRequest::open(target)) {
            on_thread("hexway: what the button names did not open".to_owned());
        }
    });
    if let Err(error) = opened {
        note(format!("hexway: what the button names could not open: {error}"));
    }
}
