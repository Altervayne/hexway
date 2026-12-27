//! What the update worker reaches outside its own files: the network, the
//! signature check, and the programs of this PC. Tests put their own in place,
//! so none of them goes online or starts anything.

// -- Std Imports --
use std::path::Path;
use std::sync::atomic::AtomicU64;

// -- Crate Imports --
use super::Places;
use crate::app::uninstall::installed_program;
use crate::config::{UPDATE_SIGNATURE_BYTES, default_update_folder, default_update_record_path};
use crate::platform::{
    ConnectionNow, Halt, SetupLock, StartRefused, WebGetError, runs_elevated, start_program_with, update_signature_holds, web_get_file,
    web_get_small,
};

/// What Setup is started with: it updates and asks nothing first.
const UPDATE_ARGUMENT: &str = "--update";

type Small = dyn Fn(&str, Halt<'_>) -> Result<Vec<u8>, WebGetError>;
type Whole = dyn Fn(&str, &Path, u64, &AtomicU64, Halt<'_>) -> Result<(), WebGetError>;
type Signed = dyn Fn(&[u8], &[u8; UPDATE_SIGNATURE_BYTES]) -> bool;
type Start = dyn Fn(&Path, &Path) -> Result<u32, StartRefused>;

pub(super) struct Reach {
    /// The page the releases hang under.
    pub(super) source: String,
    pub(super) connection: Box<dyn Fn() -> Option<ConnectionNow>>,
    pub(super) small: Box<Small>,
    pub(super) file: Box<Whole>,
    pub(super) signed: Box<Signed>,
    pub(super) elevated: Box<dyn Fn() -> bool>,
    pub(super) setup_runs: Box<dyn Fn() -> bool>,
    /// Start the program given in the folder given; its process.
    pub(super) start: Box<Start>,
}

impl Reach {
    pub(super) fn system(source: &str) -> Reach {
        Reach {
            source: source.to_owned(),
            connection: Box::new(ConnectionNow::read),
            small: Box::new(web_get_small),
            file: Box::new(web_get_file),
            signed: Box::new(update_signature_holds),
            elevated: Box::new(runs_elevated),
            setup_runs: Box::new(SetupLock::is_held),
            start: Box::new(|setup, folder| start_program_with(setup, folder, &[UPDATE_ARGUMENT.into()])),
        }
    }
}

impl Places {
    pub(super) fn system() -> Places {
        Places {
            record: default_update_record_path(),
            update: default_update_folder(),
            install: installed_program().and_then(|program| Some(program.parent()?.to_path_buf())),
        }
    }
}
