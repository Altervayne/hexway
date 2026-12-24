//! The programs of pins and tiles whose app the list no longer holds, read
//! for the names they give themselves. The UI thread asks the reads worker,
//! so neither a launch nor an icon waits behind a read, and the worker looks
//! at each one: a share or a drive that is not connected is never touched
//! and counts as not there, and a file is read again only once it was
//! written since. What it finds lands in the cache both share
//! (`program_cache`), and what the pins and tiles show follows.

// -- Std Imports --
use std::path::Path;
use std::time::SystemTime;

// -- Crate Imports --
use super::super::AppState;
use super::super::imagery::Priority;
use super::super::imagery_work::{ImageryJob, ImageryWork};
use crate::app::windows::program_cache::{ProgramKey, SharedProgramCache, held, program_path_key};
use crate::config::expand_environment_variables;
use crate::platform::{PathPresence, ProgramStrings, probe_path, program_strings};

/// The imagery job key program reads travel under.
const PROGRAM_READS: u64 = 3;

impl AppState {
    /// Ask the reads worker to look at the programs pins, tiles and ring items may
    /// show as: with `again`, every one not asked for already, so one written
    /// since is read again; else only those never looked at, or not since the
    /// installed apps changed.
    pub(in crate::app::state) fn request_program_names(&mut self, again: bool) {
        let wanted = self.wanted_programs();
        let paths = held(&self.apps.programs).ask_for(wanted, again);
        if paths.is_empty() {
            return;
        }
        let cache = std::sync::Arc::clone(&self.apps.programs);
        let job = ImageryJob { key: PROGRAM_READS, work: ImageryWork::ReadPrograms { paths, cache } };
        if !self.workers.imagery.as_mut().is_some_and(|imagery| imagery.ask(job, Priority::Bar)) {
            eprintln!("hexway: the reads worker is not running; programs keep the names they have");
        }
    }

    /// The worker read programs: the pins, Start's tiles and the open quick ring show
    /// what it found.
    pub(in crate::app::state) fn on_programs_read(&mut self) {
        self.refresh_window_lists();
        self.hand_apps_to_start();
        self.refresh_ring();
    }
}

/// Look at each program in `paths` and note in `cache` what is there. Blocking
/// file I/O: the reads worker's.
pub(in crate::app::state) fn read_programs(paths: &[String], cache: &SharedProgramCache) {
    for path in paths {
        let found = (probe_path(path) == PathPresence::Present)
            .then(|| read_program(path, cache))
            .flatten();
        held(cache).note(path, found);
    }
}

/// The program file at `path` and its names, read from its version resource
/// unless the cache holds them for this very file; `None` when it cannot be
/// read.
fn read_program(path: &str, cache: &SharedProgramCache) -> Option<(ProgramKey, ProgramStrings)> {
    let expanded = expand_environment_variables(path.trim());
    let file = std::fs::metadata(&expanded).ok()?;
    let key = ProgramKey {
        path: program_path_key(path),
        written: file.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        size: file.len(),
    };
    let known = held(cache).read_of(&key).cloned();
    let strings = known.unwrap_or_else(|| program_strings(Path::new(&expanded)).unwrap_or_default());
    Some((key, strings))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::read_programs;
    use crate::app::windows::program_cache::{SharedProgramCache, held};

    #[test]
    fn a_program_s_names_are_read_and_a_missing_one_is_not_there() {
        let kernel = r"%SystemRoot%\System32\kernel32.dll".to_owned();
        let missing = r"%SystemRoot%\System32\no such hexway program.exe".to_owned();
        let cache = SharedProgramCache::default();
        read_programs(&[kernel.clone(), missing.clone()], &cache);
        let cache = held(&cache);
        assert!(cache.exists(&kernel) && cache.strings_of(&kernel).is_some(), "a system program is read");
        assert!(!cache.exists(&missing), "a missing program");
    }
}
