//! The names programs give themselves in their version resources, kept in
//! memory only while Hexway runs. A program is read on the launcher worker,
//! and what it says is kept by its expanded, normalised path together with
//! when the file was last written and its size: a program written again is
//! read again, an unchanged one never is. The UI thread and the worker
//! share one cache. When the installed apps change, every program is looked
//! at again, and what the last look found shows until the new one lands.

// -- Std Imports --
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

// -- Crate Imports --
use super::identity::normalized_path;
use crate::platform::{ProgramStrings, expand_environment_variables};

/// A program file as it was read.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub(in crate::app) struct ProgramKey {
    /// Expanded and normalised, as `program_path_key` makes it.
    pub(in crate::app) path: String,
    pub(in crate::app) written: SystemTime,
    pub(in crate::app) size: u64,
}

/// What programs say about themselves, and which are there.
#[derive(Debug, Default)]
pub(in crate::app) struct ProgramCache {
    /// Each program file's names, by the file as it was read.
    read: HashMap<ProgramKey, ProgramStrings>,
    /// What the last look at each program found, by its path's key: the
    /// file, or nothing (gone, on a drive that is not connected, or on a
    /// share no query touches).
    looked: HashMap<String, Option<ProgramKey>>,
    /// The programs asked for and not answered yet, by their paths' keys.
    asked: HashSet<String>,
    /// The programs looked at before the installed apps last changed, by
    /// their paths' keys: asked for again, shown as found until answered.
    stale: HashSet<String>,
}

/// The cache as the UI thread and the launcher worker share it.
pub(in crate::app) type SharedProgramCache = Arc<Mutex<ProgramCache>>;

/// The cache, held for one short read or write.
pub(in crate::app) fn held(cache: &SharedProgramCache) -> MutexGuard<'_, ProgramCache> {
    cache.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The key a program's path is kept under: `%VAR%` expanded, normalised.
pub(in crate::app) fn program_path_key(path: &str) -> String {
    normalized_path(&expand_environment_variables(path))
}

impl ProgramCache {
    /// Of `paths`, those to ask the worker to look at, each marked asked:
    /// with `again`, every one not asked already, so a program written since
    /// is read again; else only those never looked at, or not since the
    /// installed apps changed.
    pub(in crate::app) fn ask_for(&mut self, paths: Vec<String>, again: bool) -> Vec<String> {
        let mut asking = Vec::new();
        for path in paths {
            let key = program_path_key(&path);
            let current = self.looked.contains_key(&key) && !self.stale.contains(&key);
            let waiting = self.asked.contains(&key) || (!again && current);
            if !waiting {
                self.asked.insert(key);
                asking.push(path);
            }
        }
        asking
    }

    /// The names read from the very file `key` names, if it was read.
    pub(in crate::app) fn read_of(&self, key: &ProgramKey) -> Option<&ProgramStrings> {
        self.read.get(key)
    }

    /// What a look at the program `path` found: the file and its names, or
    /// nothing there. The names of a file it replaced go.
    pub(in crate::app) fn note(&mut self, path: &str, found: Option<(ProgramKey, ProgramStrings)>) {
        let path = program_path_key(path);
        self.asked.remove(&path);
        self.stale.remove(&path);
        let key = found.map(|(key, strings)| {
            self.read.insert(key.clone(), strings);
            key
        });
        if let Some(Some(before)) = self.looked.insert(path, key.clone()) {
            if Some(&before) != key.as_ref() {
                self.read.remove(&before);
            }
        }
    }

    /// Whether the program at `path` was there at the last look.
    pub(in crate::app) fn exists(&self, path: &str) -> bool {
        self.looked.get(&program_path_key(path)).is_some_and(Option::is_some)
    }

    /// The names of the program at `path`, as the last look read them.
    pub(in crate::app) fn strings_of(&self, path: &str) -> Option<&ProgramStrings> {
        let key = self.looked.get(&program_path_key(path))?.as_ref()?;
        self.read.get(key)
    }

    /// The installed apps changed: every program is to be looked at again,
    /// and what the last look found shows until then.
    pub(in crate::app) fn look_again(&mut self) {
        self.stale = self.looked.keys().cloned().collect();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ProgramCache, ProgramKey, program_path_key};
    use crate::platform::ProgramStrings;
    use std::time::{Duration, SystemTime};

    const TOOL: &str = r"C:\Tools\ArtCraft\ArtCraft.exe";

    fn key(path: &str, written: u64, size: u64) -> ProgramKey {
        ProgramKey {
            path: program_path_key(path),
            written: SystemTime::UNIX_EPOCH + Duration::from_secs(written),
            size,
        }
    }

    fn named(description: &str) -> ProgramStrings {
        ProgramStrings {
            description: Some(description.to_owned()),
            product: None,
        }
    }

    #[test]
    fn a_program_is_kept_by_its_path_its_write_time_and_its_size() {
        let mut cache = ProgramCache::default();
        cache.note(TOOL, Some((key(TOOL, 10, 400), named("ArtCraft"))));
        assert!(cache.read_of(&key(r"c:\tools\artcraft\ARTCRAFT.exe", 10, 400)).is_some(), "one path, whatever its case");
        assert!(cache.read_of(&key(TOOL, 11, 400)).is_none(), "written again: read again");
        assert!(cache.read_of(&key(TOOL, 10, 401)).is_none(), "another size: read again");
        assert_eq!(cache.strings_of("c:/TOOLS/artcraft/artcraft.exe"), Some(&named("ArtCraft")));
        cache.note(TOOL, Some((key(TOOL, 11, 500), named("ArtCraft 2"))));
        assert!(cache.read_of(&key(TOOL, 10, 400)).is_none(), "the file it replaced goes");
        assert_eq!(cache.strings_of(TOOL), Some(&named("ArtCraft 2")));
        assert!(cache.exists(TOOL));
        cache.note(TOOL, None);
        assert!(!cache.exists(TOOL) && cache.strings_of(TOOL).is_none(), "gone");
    }

    #[test]
    fn a_program_is_asked_for_once_until_answered_and_again_only_when_asked_to() {
        let mut cache = ProgramCache::default();
        assert_eq!(cache.ask_for(vec![TOOL.to_owned()], false), [TOOL]);
        assert!(cache.ask_for(vec![TOOL.to_owned()], true).is_empty(), "already asked");
        cache.note(TOOL, Some((key(TOOL, 10, 400), named("ArtCraft"))));
        assert!(cache.ask_for(vec![TOOL.to_owned()], false).is_empty(), "looked at");
        assert_eq!(cache.ask_for(vec![TOOL.to_owned()], true), [TOOL], "a new list looks again");
        cache.note(TOOL, Some((key(TOOL, 10, 400), named("ArtCraft"))));
        cache.look_again();
        assert_eq!(cache.strings_of(TOOL), Some(&named("ArtCraft")), "what it found shows meanwhile");
        assert_eq!(cache.ask_for(vec![TOOL.to_owned()], false), [TOOL], "the apps changed: asked again");
        assert!(cache.ask_for(vec![TOOL.to_owned()], false).is_empty(), "once");
        cache.note(TOOL, None);
        assert!(!cache.exists(TOOL), "the new answer replaces it");
        assert!(cache.ask_for(vec![TOOL.to_owned()], false).is_empty(), "and stays current");
    }
}
