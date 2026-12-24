//! The store's files on disk: their names, the listing of the items' files,
//! the one way a file is written, and the renames that set a file or the
//! whole store aside. Every file is written in `tmp\`, synced and read back,
//! then renamed into place, so its own name only ever holds a whole file.

// -- Std Imports --
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

// -- Crate Imports --
use crate::config::module_history::write_through;
use crate::config::{KeepingRename, utc_stamp};

pub(super) const KEY_NAME: &str = "key.hbk";
pub(super) const INDEX_NAME: &str = "index.hbx";
pub(super) const BLOB_EXTENSION: &str = ".hbi";
pub(super) const DAMAGED_EXTENSION: &str = ".bad";
const ITEMS_NAME: &str = "items";
const TEMPORARY_NAME: &str = "tmp";
pub(super) const TEMPORARY_EXTENSION: &str = ".tmp";
/// Between a store's name and the day it was moved aside.
pub(super) const STORE_ASIDE: &str = ".unreadable-";
/// Past what the most items the history keeps can take. A longer index is cut
/// there, and so reads as damaged.
pub(super) const MOST_INDEX: u64 = 256 * 1024 * 1024;
const ID_DIGITS: usize = 16;
// The most names tried when setting something aside.
pub(super) const NAME_TRIES: u32 = 1000;

/// The folder of one store, which may not exist yet.
pub(super) struct StoreFiles {
    pub(super) folder: PathBuf,
    /// The platform's never-replace move.
    pub(super) rename: KeepingRename,
}

/// The items that have a file, and those whose file was set aside as damaged.
#[derive(Debug, Default)]
pub(super) struct Listing {
    pub(super) blobs: BTreeSet<u64>,
    pub(super) damaged: BTreeSet<u64>,
}

impl StoreFiles {
    pub(super) fn key(&self) -> PathBuf {
        self.folder.join(KEY_NAME)
    }

    pub(super) fn index(&self) -> PathBuf {
        self.folder.join(INDEX_NAME)
    }

    pub(super) fn blob(&self, id: u64) -> PathBuf {
        self.items().join(format!("{id:016x}{BLOB_EXTENSION}"))
    }

    pub(super) fn damaged_blob(&self, id: u64) -> PathBuf {
        self.items().join(format!("{id:016x}{DAMAGED_EXTENSION}"))
    }

    pub(super) fn items(&self) -> PathBuf {
        self.folder.join(ITEMS_NAME)
    }

    pub(super) fn temporaries(&self) -> PathBuf {
        self.folder.join(TEMPORARY_NAME)
    }

    /// The items' files, by the names this store writes; any other name is
    /// not its own.
    pub(super) fn list(&self) -> io::Result<Listing> {
        let mut listing = Listing::default();
        for path in files_in(&self.items())? {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if let Some(id) = name.strip_suffix(BLOB_EXTENSION).and_then(id_of) {
                listing.blobs.insert(id);
            } else if let Some(id) = name.strip_suffix(DAMAGED_EXTENSION).and_then(id_of) {
                listing.damaged.insert(id);
            }
        }
        Ok(listing)
    }

    /// Write sealed `bytes` as a new file at `path`; a name already taken is
    /// `AlreadyExists` and its file is left as it is.
    pub(super) fn write_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.write(path, bytes, self.rename)
    }

    /// Write sealed `bytes` at `path`, over the file there.
    pub(super) fn write_over(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.write(path, bytes, |from, to| std::fs::rename(from, to))
    }

    fn write(&self, path: &Path, bytes: &[u8], rename: fn(&Path, &Path) -> io::Result<()>) -> io::Result<()> {
        std::fs::create_dir_all(self.items())?;
        std::fs::create_dir_all(self.temporaries())?;
        let mut name = path.file_name().unwrap_or_default().to_owned();
        name.push(TEMPORARY_EXTENSION);
        write_through(&self.temporaries().join(name), path, bytes, |from, to| {
            #[cfg(test)]
            crash_before_rename(to);
            rename(from, to)
        })
    }

    /// Give the file of a damaged item its `.bad` name.
    pub(super) fn set_blob_aside(&self, id: u64) -> bool {
        (self.rename)(&self.blob(id), &self.damaged_blob(id)).is_ok()
    }

    /// Keep the bytes of a damaged index under the first free `.bad` name. A
    /// copy, so that its date is the day it was set aside.
    pub(super) fn set_index_aside(&self) -> io::Result<()> {
        let bytes = std::fs::read(self.index())?;
        free_name(&format!("{INDEX_NAME}{DAMAGED_EXTENSION}"), |name| self.write_new(&self.folder.join(name), &bytes))
    }

    /// Keep the bytes of a damaged key file under the first free `.bad` name.
    pub(super) fn copy_key_aside(&self, bytes: &[u8]) -> io::Result<()> {
        free_name(&format!("{KEY_NAME}{DAMAGED_EXTENSION}"), |name| self.write_new(&self.folder.join(name), bytes))
    }

    /// Move the whole store to `<store>.unreadable-<yyyymmdd>` beside it, the
    /// UTC day of `now`, in milliseconds.
    pub(super) fn set_store_aside(&self, now: u64) -> io::Result<()> {
        let day: String = utc_stamp(now / 1000).chars().take_while(|&unit| unit != 'T').filter(|&unit| unit != '-').collect();
        let name = self.folder.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        self.rename_free(&self.folder, &format!("{name}{STORE_ASIDE}{day}"))
    }

    /// Rename `path` to `name` in its folder, or `name-2` and on when taken.
    fn rename_free(&self, path: &Path, name: &str) -> io::Result<()> {
        free_name(name, |name| (self.rename)(path, &path.with_file_name(name)))
    }

    /// Whether the file of `id` was written more than `age` before `now`, in
    /// milliseconds since 1970.
    pub(super) fn is_older(&self, id: u64, age: Duration, now: u64) -> bool {
        written_before(&self.blob(id), age, now)
    }
}

/// Run `make` with `name`, or `name-2` and on while the name is taken.
fn free_name(name: &str, make: impl Fn(&str) -> io::Result<()>) -> io::Result<()> {
    for number in 1..=NAME_TRIES {
        let numbered = if number == 1 { name.to_owned() } else { format!("{name}-{number}") };
        match make(&numbered) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            done => return done,
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "every set-aside name is taken"))
}

/// Whether the file at `path` is dated more than `age` before `now`, in
/// milliseconds since 1970.
pub(super) fn written_before(path: &Path, age: Duration, now: u64) -> bool {
    let written = std::fs::metadata(path).and_then(|metadata| metadata.modified()).ok();
    let written = written.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    written.is_some_and(|written| Duration::from_millis(now).saturating_sub(written) > age)
}

/// Delete the file at `path`; whether it is gone.
pub(super) fn delete(path: &Path) -> bool {
    match std::fs::remove_file(path) {
        Ok(()) => true,
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    }
}

/// The first `most` bytes of the file at `path`; `None` when there is none.
pub(super) fn read_if_there(path: &Path, most: u64) -> io::Result<Option<Vec<u8>>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// The paths in `folder`, none when it does not exist.
pub(super) fn files_in(folder: &Path) -> io::Result<Vec<PathBuf>> {
    match std::fs::read_dir(folder) {
        Ok(listed) => listed.map(|entry| Ok(entry?.path())).collect(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// The id a file name states: 16 lower-case hexadecimal digits.
pub(super) fn id_of(name: &str) -> Option<u64> {
    let digits = name.len() == ID_DIGITS && name.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    digits.then(|| u64::from_str_radix(name, 16).ok())?
}

#[cfg(test)]
fn crash_before_rename(path: &Path) {
    use super::{CrashPoint, crash_at};
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    for kind in [KEY_NAME, INDEX_NAME, BLOB_EXTENSION] {
        if name.ends_with(kind) {
            crash_at(CrashPoint::BeforeRename(kind));
        }
    }
}
