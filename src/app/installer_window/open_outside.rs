//! Opening what a button names, a folder, a web page or a Windows settings
//! page, through the shell on a thread of its own: the shell can take its
//! time, and the window keeps drawing meanwhile.

// -- Crate Imports --
use crate::platform::{ComApartment, LaunchOutcome, LaunchRequest, launch};

/// Open `target` through the shell, off the window's thread.
pub(in crate::app) fn open_outside(target: String) {
    let opened = std::thread::Builder::new().name("installer-open".to_owned()).spawn(move || {
        let _apartment = ComApartment::enter_single_threaded();
        if let LaunchOutcome::Failed { .. } = launch(&LaunchRequest::open(target)) {
            eprintln!("hexway: what the button names did not open");
        }
    });
    if let Err(error) = opened {
        eprintln!("hexway: what the button names could not open: {error}");
    }
}
