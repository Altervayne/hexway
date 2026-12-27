//! The old programs an update left kept because its new Hexway had not proved
//! itself when Setup was done: that Hexway takes them away once it has run a
//! while and answers, so the next Setup offers them no more. One that ends
//! before that, or hangs, leaves them there to go back to. So does one the
//! record does not name: a putting back was cut short, and Setup ends it.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::facts::PREVIOUS;
use super::staging::Staging;
use super::start_watch::PROVEN_AFTER;
use super::way_back::hexway_in;
use crate::app::install_folder::trusted_record;
use crate::config::InstallRecord;
use crate::platform::{SetupLock, look_at_threads};
use crate::sha256::sha256_hex;

/// Take away the programs kept beside this Hexway once it has run a while with
/// its windows answering. Waits on a thread of its own, which ends with
/// Hexway; none starts when nothing is kept.
pub fn clear_kept_programs() {
    let Some((folder, program)) = kept_beside() else {
        return;
    };
    let cleared = std::thread::Builder::new().name("kept-programs".to_owned()).spawn(move || {
        loop {
            std::thread::sleep(PROVEN_AFTER);
            // A Setup still open takes care of them itself, or is done soon.
            if look_at_threads(std::process::id()).ui == Some(false) && !SetupLock::is_held() {
                return clear_in(&folder, &program, trusted_record(&folder).as_ref());
            }
        }
    });
    if let Err(error) = cleared {
        eprintln!("hexway: the kept programs stay for now: {error}");
    }
}

/// The folder of this Hexway and its program, when programs are kept there.
fn kept_beside() -> Option<(PathBuf, PathBuf)> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent().filter(|folder| folder.join(PREVIOUS).exists())?.to_path_buf();
    Some((folder, program))
}

/// Take away the programs kept in `folder`, which `record` says is the
/// install, once the Hexway it names is the `program` that runs.
fn clear_in(folder: &Path, program: &Path, record: Option<&InstallRecord>) {
    let named = record.filter(|record| !record.interrupted()).and_then(hexway_in);
    if named.is_some_and(|named| std::fs::read(program).is_ok_and(|bytes| sha256_hex(&bytes) == named.sha256)) {
        Staging::new(folder.to_path_buf()).clean_all();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PREVIOUS, clear_in, sha256_hex};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::config::{InstallRecord, ProgramRecord};

    #[test]
    fn a_started_hexway_clears_the_kept_programs_of_a_finished_install_that_names_it_alone() {
        let scratch = ScratchFolder::new("kept_programs");
        let kept = scratch.path.join(PREVIOUS);
        std::fs::create_dir(&kept).expect("scratch");
        std::fs::write(kept.join("hexway.exe"), b"old").expect("scratch");
        let program = scratch.path.join("hexway.exe");
        std::fs::write(&program, b"new").expect("scratch");
        clear_in(&scratch.path, &program, None);
        assert!(kept.join("hexway.exe").exists(), "no install of this Hexway's");
        let hexway = ProgramRecord { token: "hexway".to_owned(), sha256: sha256_hex(b"new"), ..ProgramRecord::default() };
        let mut record = InstallRecord { installing: Some("1.1.0".to_owned()), programs: vec![hexway], ..InstallRecord::default() };
        clear_in(&scratch.path, &program, Some(&record));
        assert!(kept.join("hexway.exe").exists(), "under way: Setup finishes it");
        record.installing = None;
        std::fs::write(&program, b"old").expect("scratch");
        clear_in(&scratch.path, &program, Some(&record));
        assert!(kept.join("hexway.exe").exists(), "a putting back was cut short");
        std::fs::write(&program, b"new").expect("scratch");
        clear_in(&scratch.path, &program, Some(&record));
        assert!(!kept.exists());
    }
}
