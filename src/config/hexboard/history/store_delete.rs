//! Deleting the history whole, for a person who takes Hexboard away and asks
//! for it: the store and every store moved aside, and nothing else of
//! Hexboard's folder. It asks nothing of the list or the key, starts no new
//! store, and holds both the store's and the watcher's lock, so it never runs
//! beside a program that records. Whether any of it is left is asked by name
//! alone, with no lock and no file opened.

// -- Std Imports --
use std::io;
use std::path::Path;

// -- Crate Imports --
use super::outcome::StoreError;
use super::own_files::{FolderKind, kind_of};
use super::store_files::StoreFiles;
use super::watcher_lock::WatcherLock;
use crate::config::write_lock::WriteLock;

/// Delete the store at `store` and the stores moved aside beside it; how many
/// of their files are still there. Refused as `Linked`, with nothing deleted,
/// when Hexboard's folder, the store or a folder in it is a link. A store that
/// is not there is deleted, and nothing is made.
pub fn delete_history(store: &Path) -> Result<usize, StoreError> {
    let Some(parent) = store.parent() else {
        return Ok(0);
    };
    match kind_of(parent).map_err(StoreError::Unreadable)? {
        Some(FolderKind::Own) => {}
        Some(FolderKind::Linked) => return Err(StoreError::Linked),
        None | Some(FolderKind::NoFolder) => return Ok(0),
    }
    let _watcher = WatcherLock::take(store).map_err(StoreError::Locked)?;
    let _writer = WriteLock::take(store).map_err(StoreError::Locked)?;
    // Nothing here moves a file.
    let files = StoreFiles { folder: store.to_path_buf(), rename: |_, _| Err(io::ErrorKind::Unsupported.into()) };
    if files.is_linked().map_err(StoreError::Unreadable)? {
        return Err(StoreError::Linked);
    }
    Ok(files.delete_whole() + files.delete_stores_aside())
}

/// Whether the store at `store`, or one moved aside beside it, is still there:
/// a file of its own, or a folder that cannot be looked into.
pub fn history_left(store: &Path) -> bool {
    // Nothing here moves a file.
    StoreFiles { folder: store.to_path_buf(), rename: |_, _| Err(io::ErrorKind::Unsupported.into()) }.is_left()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{delete_history, history_left};
    use crate::config::hexboard::history::test_store::{KEYS, TestKeys, files_under, folder, ingest, store, store_with};
    use crate::config::hexboard::history::{StoreError, WatcherLock};
    use crate::config::scratch::ScratchDirectory;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::Path;

    // Another program's handle that lets the file be read but not deleted.
    const SHARE_READ: u32 = 1;

    fn junction(link: &Path, target: &Path) {
        let mut make = std::process::Command::new("cmd");
        make.args(["/c", "mklink", "/J"]).arg(link).arg(target).stdout(std::process::Stdio::null());
        assert!(make.status().expect("cmd runs").success());
    }

    fn names(folder: &Path) -> Vec<String> {
        files_under(folder).into_iter().map(|(name, _)| name).collect()
    }

    #[test]
    fn the_store_and_the_ones_moved_aside_go_and_the_rest_of_the_folder_stays() {
        let scratch = ScratchDirectory::new("hexboard_delete_whole");
        let hexboard = scratch.path.join("Hexboard");
        ingest(&mut store(&scratch), 1);
        // Another account's key moves the first store aside.
        ingest(&mut store_with(&scratch, TestKeys { account: 2, ..KEYS }), 2);
        for mine in ["state.ini", "notes.txt", "store.txt"] {
            std::fs::write(hexboard.join(mine), b"mine").unwrap();
        }
        std::fs::create_dir_all(hexboard.join("backups")).unwrap();
        std::fs::write(hexboard.join("backups").join("key.hbk"), b"mine").unwrap();
        assert!(history_left(&folder(&scratch)));
        assert_eq!(delete_history(&folder(&scratch)).unwrap(), 0);
        assert!(!history_left(&folder(&scratch)), "the rest of the folder is no history");
        let left = names(&hexboard);
        assert_eq!(left, ["backups/key.hbk", "notes.txt", "state.ini", "store.lock", "store.txt", "watcher.lock"]);
        assert!(!folder(&scratch).exists());
        assert_eq!(delete_history(&folder(&scratch)).unwrap(), 0, "a second time there is nothing to do");
    }

    #[test]
    fn a_store_moved_aside_alone_a_held_item_and_a_link_count_as_left_and_an_empty_folder_does_not() {
        let scratch = ScratchDirectory::new("hexboard_left");
        let store = folder(&scratch);
        std::fs::create_dir_all(store.join("items")).unwrap();
        std::fs::write(store.join("notes.txt"), b"mine").unwrap();
        assert!(!history_left(&store), "none of its own names");
        let item = store.join("items").join("00000000000000aa.hbi");
        std::fs::write(&item, b"sealed").unwrap();
        assert!(history_left(&store));
        std::fs::remove_file(&item).unwrap();
        let aside = scratch.path.join("Hexboard").join("store.unreadable-20261220");
        std::fs::create_dir_all(&aside).unwrap();
        std::fs::write(aside.join("key.hbk"), b"sealed").unwrap();
        assert!(history_left(&store));
        std::fs::remove_dir_all(&aside).unwrap();
        assert!(!history_left(&store));
        std::fs::remove_dir_all(&store).unwrap();
        junction(&store, &scratch.path);
        assert!(history_left(&store), "a link may lead to one");
        std::fs::remove_dir(&store).unwrap();
    }

    #[test]
    fn with_no_folder_nothing_is_made() {
        let scratch = ScratchDirectory::new("hexboard_delete_none");
        assert!(!history_left(&folder(&scratch)));
        assert_eq!(delete_history(&folder(&scratch)).unwrap(), 0);
        assert!(!scratch.path.join("Hexboard").exists());
    }

    #[test]
    fn a_link_anywhere_on_the_way_deletes_nothing() {
        let target = ScratchDirectory::new("hexboard_delete_link_target");
        ingest(&mut store(&target), 9);
        let kept = files_under(&target.path);
        for link in ["Hexboard", "Hexboard/store", "Hexboard/store/items"] {
            let scratch = ScratchDirectory::new("hexboard_delete_link");
            let at = link.split('/').fold(scratch.path.clone(), |path, part| path.join(part));
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            junction(&at, &link.split('/').fold(target.path.clone(), |path, part| path.join(part)));
            assert!(matches!(delete_history(&folder(&scratch)), Err(StoreError::Linked)), "{link}");
            // The junction goes before its folder is cleared away.
            std::fs::remove_dir(&at).unwrap();
        }
        let after: Vec<_> = files_under(&target.path).into_iter().filter(|(name, _)| !name.ends_with(".lock")).collect();
        let before: Vec<_> = kept.into_iter().filter(|(name, _)| !name.ends_with(".lock")).collect();
        assert!(after == before, "what the links led to is whole");
    }

    #[test]
    fn a_program_that_records_keeps_it_and_a_held_file_is_counted() {
        let scratch = ScratchDirectory::new("hexboard_delete_held");
        ingest(&mut store(&scratch), 1);
        let store = folder(&scratch);
        let before = files_under(&store);
        let recording = WatcherLock::take(&store).unwrap();
        assert!(matches!(delete_history(&store), Err(StoreError::Locked(_))));
        assert!(files_under(&store) == before);
        drop(recording);
        let held = std::fs::OpenOptions::new().read(true).share_mode(SHARE_READ).open(store.join("key.hbk")).unwrap();
        assert_eq!(delete_history(&store).unwrap(), 1);
        drop(held);
        assert_eq!(delete_history(&store).unwrap(), 0);
        assert!(!store.exists());
    }
}
