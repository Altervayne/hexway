//! Deleting the store's files other than the listed items: temporaries, what
//! was set aside, and whole stores moved aside. Only a file whose name this
//! store gives is deleted, and a folder that is a link is never entered: what
//! it leads to is not the store's own. Whatever is there and cannot be
//! deleted, or looked into, is counted.

// -- Std Imports --
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

// -- Crate Imports --
use super::store_files::{
    BLOB_EXTENSION, DAMAGED_EXTENSION, INDEX_NAME, KEY_NAME, NAME_TRIES, STORE_ASIDE, StoreFiles, TEMPORARY_EXTENSION,
    delete, files_in, id_of, written_before,
};

const DAY_DIGITS: usize = 8;

impl StoreFiles {
    /// Whether the store, or a folder in it, is a link to somewhere else.
    pub(super) fn is_linked(&self) -> io::Result<bool> {
        for folder in [self.folder.clone(), self.items(), self.temporaries()] {
            if kind_of(&folder)? == Some(FolderKind::Linked) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Delete what a crash left in `tmp\`; how many are still there. Every
    /// writer holds the store's lock, so nothing there is being written.
    pub(super) fn sweep_temporaries(&self) -> usize {
        delete_named(&self.temporaries(), is_temporary)
    }

    /// Delete the indexes and key files set aside; how many are still there.
    pub(super) fn delete_set_aside(&self) -> usize {
        delete_named(&self.folder, is_file_aside)
    }

    /// Delete those of them dated more than `age` before `now`, in milliseconds.
    /// One that stays is tried again at the next save.
    pub(super) fn delete_old_set_aside(&self, age: Duration, now: u64) {
        for path in files_in(&self.folder).unwrap_or_default() {
            if is_file_aside(name_of(&path)) && written_before(&path, age, now) {
                delete(&path);
            }
        }
    }

    /// Delete the stores moved aside beside this one; how many of their files
    /// are still there. A folder that then holds nothing goes too.
    pub(super) fn delete_stores_aside(&self) -> usize {
        let (Some(parent), Some(store)) = (self.folder.parent(), self.folder.file_name().and_then(|name| name.to_str())) else {
            return 0;
        };
        let Ok(beside) = files_in(parent) else {
            return 1;
        };
        let aside = beside.into_iter().filter(|path| is_store_aside(name_of(path), store));
        aside.map(|folder| StoreFiles { folder, rename: self.rename }.delete_whole()).sum()
    }

    /// Whether this store, or one moved aside beside it, holds a file of its
    /// own, or cannot be looked into. Names alone are read, no file is opened.
    pub(super) fn is_left(&self) -> bool {
        let beside = self.folder.parent().map(files_in).and_then(Result::ok).unwrap_or_default();
        let name = self.folder.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        let aside = beside.into_iter().filter(|path| is_store_aside(name_of(path), name));
        let stores = aside.map(|folder| StoreFiles { folder, rename: self.rename });
        self.holds_files() || stores.into_iter().any(|store| store.holds_files())
    }

    fn holds_files(&self) -> bool {
        let holds = |folder: &Path, ours: fn(&str) -> bool| named(folder, ours).is_none_or(|paths| !paths.is_empty());
        holds(&self.folder, is_store_file) || holds(&self.items(), is_item_file) || holds(&self.temporaries(), is_temporary)
    }

    /// Delete this store whole, its own folder included once it is empty; how
    /// many of its files are still there.
    pub(super) fn delete_whole(&self) -> usize {
        match kind_of(&self.folder) {
            Ok(Some(FolderKind::Own)) => {}
            // No store is a file.
            Ok(None | Some(FolderKind::NoFolder)) => return 0,
            Ok(Some(FolderKind::Linked)) | Err(_) => return 1,
        }
        let left = delete_named(&self.items(), is_item_file) + self.sweep_temporaries() + delete_named(&self.folder, is_store_file);
        for folder in [self.items(), self.temporaries(), self.folder.clone()] {
            // On a link this would delete the link; one with files in it stays.
            if matches!(kind_of(&folder), Ok(Some(FolderKind::Own))) {
                let _ = std::fs::remove_dir(folder);
            }
        }
        left
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FolderKind {
    Own,
    /// A junction or a symbolic link.
    Linked,
    NoFolder,
}

/// What is at `folder` itself; `None` when nothing is.
pub(super) fn kind_of(folder: &Path) -> io::Result<Option<FolderKind>> {
    match std::fs::symlink_metadata(folder) {
        Ok(metadata) if metadata.file_type().is_symlink() => Ok(Some(FolderKind::Linked)),
        Ok(metadata) if metadata.is_dir() => Ok(Some(FolderKind::Own)),
        Ok(_) => Ok(Some(FolderKind::NoFolder)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Delete the files in `folder` whose name `ours` accepts; how many are still
/// there. A link, or a folder that cannot be listed, counts as one.
fn delete_named(folder: &Path, ours: impl Fn(&str) -> bool) -> usize {
    named(folder, ours).map_or(1, |paths| paths.iter().filter(|path| !delete(path)).count())
}

/// The files in `folder` whose name `ours` accepts; none when there is no
/// folder, `None` for a link or a folder that cannot be listed.
fn named(folder: &Path, ours: impl Fn(&str) -> bool) -> Option<Vec<PathBuf>> {
    match kind_of(folder) {
        Ok(Some(FolderKind::Own)) => {}
        Ok(None | Some(FolderKind::NoFolder)) => return Some(Vec::new()),
        Ok(Some(FolderKind::Linked)) | Err(_) => return None,
    }
    let paths = files_in(folder).ok()?;
    Some(paths.into_iter().filter(|path| ours(name_of(path))).collect())
}

fn name_of(path: &Path) -> &str {
    path.file_name().and_then(|name| name.to_str()).unwrap_or_default()
}

/// The key, the index, and either set aside.
fn is_store_file(name: &str) -> bool {
    [KEY_NAME, INDEX_NAME].contains(&name) || is_file_aside(name)
}

fn is_file_aside(name: &str) -> bool {
    [KEY_NAME, INDEX_NAME].iter().any(|file| {
        name.strip_prefix(file).and_then(|rest| rest.strip_prefix(DAMAGED_EXTENSION)).is_some_and(is_number_or_nothing)
    })
}

/// What a write cut short leaves in `tmp\`.
fn is_temporary(name: &str) -> bool {
    name.strip_suffix(TEMPORARY_EXTENSION).is_some_and(|name| is_store_file(name) || is_item_file(name))
}

fn is_item_file(name: &str) -> bool {
    [BLOB_EXTENSION, DAMAGED_EXTENSION].iter().any(|extension| name.strip_suffix(extension).and_then(id_of).is_some())
}

/// Whether `name` is `<store>.unreadable-<yyyymmdd>`, numbered or not.
fn is_store_aside(name: &str, store: &str) -> bool {
    let day = name.strip_prefix(store).and_then(|rest| rest.strip_prefix(STORE_ASIDE));
    day.and_then(|rest| rest.split_at_checked(DAY_DIGITS))
        .is_some_and(|(day, rest)| day.bytes().all(|byte| byte.is_ascii_digit()) && is_number_or_nothing(rest))
}

/// Whether `rest` is what a taken name adds: nothing, or `-2` and on.
fn is_number_or_nothing(rest: &str) -> bool {
    let number = rest.strip_prefix('-').and_then(|digits| digits.parse::<u32>().ok().filter(|number| number.to_string() == digits));
    rest.is_empty() || number.is_some_and(|number| (2..=NAME_TRIES).contains(&number))
}
