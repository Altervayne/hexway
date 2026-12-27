//! The folder a downloaded Setup waits in: `update`, and in it a new one with
//! a name nobody could guess, holding Setup and nothing else, so no other file
//! lies beside a program about to start. The signed words of the release stay
//! in `update` itself, for the next start to say what came. Nothing is
//! followed through a link, and nothing is removed but what is made here.

// -- Std Imports --
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

// -- Crate Imports --
use crate::app::uninstall::is_link;
use crate::config::{MOST_UPDATE_BYTES, default_update_folder};
use crate::platform::{create_private_folder, final_path_at};

const WORDS: &str = "update.txt";
/// The letters of a waiting folder's name.
const NAME_LETTERS: usize = 32;

/// Clear the update's folder on this PC, for the uninstaller. Returns whether
/// nothing is left of it.
pub(in crate::app) fn clear_update_folder() -> bool {
    default_update_folder().is_none_or(|root| clear(&root))
}

/// Make a new folder in `root` for one Setup: its path, every link on the way
/// followed. A `root` that is itself a link is refused.
pub(super) fn make_waiting_folder(root: &Path) -> Result<PathBuf, String> {
    let said = |error: std::io::Error| format!("{}: {error}", root.display());
    std::fs::create_dir_all(root).map_err(said)?;
    if !is_plain_folder(root) {
        return Err(format!("{} is a link", root.display()));
    }
    let folder = root.join(new_name());
    create_private_folder(&folder)?;
    final_path_at(&folder).ok_or_else(|| format!("{}: moved", folder.display()))
}

/// Whether `folder` holds the file `name` and nothing else.
pub(super) fn holds_only(folder: &Path, name: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return false;
    };
    let names: Vec<_> = entries.map(|entry| entry.ok().map(|entry| entry.file_name())).collect();
    matches!(names.as_slice(), [Some(only)] if only == name)
}

/// Keep the signed words of the release about to be installed.
pub(super) fn keep_words(root: &Path, words: &[u8]) -> Result<(), String> {
    let path = root.join(WORDS);
    remove_file(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut options = std::fs::OpenOptions::new();
    let written = options.write(true).create_new(true).open(&path);
    written.and_then(|mut file| std::io::Write::write_all(&mut file, words)).map_err(|error| format!("{}: {error}", path.display()))
}

/// The words kept in `root`, unread and unverified.
pub(super) fn kept_words(root: &Path) -> Option<Vec<u8>> {
    let path = root.join(WORDS);
    let metadata = std::fs::symlink_metadata(&path).ok()?;
    let fits = is_plain_folder(root) && metadata.is_file() && !is_link(&metadata) && metadata.len() <= MOST_UPDATE_BYTES as u64;
    fits.then(|| std::fs::read(&path).ok()).flatten()
}

/// Remove the waiting folders of `root`, the words, then `root`. It stops at
/// the first refusal, with the words still there: a Setup that runs keeps its
/// own file. Returns whether nothing of the update is left.
pub(super) fn clear(root: &Path) -> bool {
    match std::fs::symlink_metadata(root) {
        Err(error) => return error.kind() == ErrorKind::NotFound,
        // Not one made here: what it leads to is not Hexway's to remove.
        Ok(metadata) if is_link(&metadata) || !metadata.is_dir() => return true,
        Ok(_) => {}
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return false;
    };
    let mut waiting = entries.flatten().filter(|entry| entry.file_name().to_str().is_some_and(is_waiting_name));
    if !waiting.all(|entry| clear_waiting(&entry.path())) {
        return false;
    }
    let gone = remove_file(&root.join(WORDS)).is_ok();
    // A file of someone else's keeps it.
    let _ = std::fs::remove_dir(root);
    gone
}

/// Remove the waiting folder `folder` and the files in it.
pub(super) fn clear_waiting(folder: &Path) -> bool {
    match std::fs::symlink_metadata(folder) {
        Err(error) => return error.kind() == ErrorKind::NotFound,
        // The link alone goes, never what it leads to.
        Ok(metadata) if is_link(&metadata) => return std::fs::remove_dir(folder).is_ok(),
        Ok(metadata) if !metadata.is_dir() => return true,
        Ok(_) => {}
    }
    let Ok(entries) = std::fs::read_dir(folder) else {
        return false;
    };
    let emptied = entries.flatten().all(|entry| {
        let path = entry.path();
        let folder_or_link = std::fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_dir());
        // A folder with something in it stays: nothing here makes one.
        if folder_or_link { std::fs::remove_dir(&path).is_ok() } else { remove_file(&path).is_ok() }
    });
    emptied && std::fs::remove_dir(folder).is_ok()
}

fn remove_file(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn is_plain_folder(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir() && !is_link(&metadata))
}

/// A name no other program can have made ready: each half comes from a state
/// the system seeds.
fn new_name() -> String {
    let half = || RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", half(), half())
}

fn is_waiting_name(name: &str) -> bool {
    name.len() == NAME_LETTERS && name.bytes().all(|letter| matches!(letter, b'0'..=b'9' | b'a'..=b'f'))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{clear, holds_only, is_waiting_name, keep_words, kept_words, make_waiting_folder};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::platform::{HeldSetup, HoldRefused, final_path_at};
    use crate::sha256::sha256;

    #[test]
    fn each_setup_gets_a_new_folder_and_a_link_is_never_one() {
        let scratch = ScratchFolder::new("update_made");
        let root = scratch.path.join("Hexway").join("update");
        let made = [(); 2].map(|()| make_waiting_folder(&root).unwrap());
        assert_ne!(made[0], made[1]);
        assert!(made.iter().all(|folder| is_waiting_name(folder.file_name().unwrap().to_str().unwrap())));
        let (linked, elsewhere) = (scratch.path.join("linked"), scratch.path.join("elsewhere"));
        std::fs::create_dir(&elsewhere).unwrap();
        scratch.junction(&linked, &elsewhere);
        assert!(make_waiting_folder(&linked).is_err());
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0, "nothing was made through it");
    }

    #[test]
    fn a_waiting_folder_swapped_for_a_link_holds_no_setup() {
        let scratch = ScratchFolder::new("update_swapped");
        let folder = make_waiting_folder(&scratch.path.join("update")).unwrap();
        let other = scratch.path.join("other");
        std::fs::create_dir(&other).unwrap();
        std::fs::write(other.join("setup.exe"), b"setup").unwrap();
        std::fs::remove_dir(&folder).unwrap();
        scratch.junction(&folder, &other);
        let check = |folder: &std::path::Path| HeldSetup::check(&folder.join("setup.exe"), folder, 5, &sha256(b"setup"));
        assert_eq!(check(&folder).unwrap_err(), HoldRefused::Elsewhere, "the very bytes, in another folder");
        let real = final_path_at(&other).unwrap();
        assert_eq!(check(&real).unwrap().path(), real.join("setup.exe"));
    }

    #[test]
    fn a_folder_with_a_file_beside_setup_does_not_hold_setup_alone() {
        let scratch = ScratchFolder::new("update_alone");
        let folder = make_waiting_folder(&scratch.path.join("update")).unwrap();
        assert!(!holds_only(&folder, "setup.exe"));
        std::fs::write(folder.join("setup.exe"), b"setup").unwrap();
        assert!(holds_only(&folder, "setup.exe"));
        std::fs::write(folder.join("version.dll"), b"planted").unwrap();
        assert!(!holds_only(&folder, "setup.exe"));
        assert!(!holds_only(&folder.join("gone"), "setup.exe"));
    }

    #[test]
    fn clearing_takes_what_was_made_here_and_nothing_through_a_link_or_of_anyone_else_s() {
        let scratch = ScratchFolder::new("update_cleared");
        let root = scratch.path.join("update");
        assert!(clear(&root), "nothing there");
        let folder = make_waiting_folder(&root).unwrap();
        std::fs::write(folder.join("setup.exe"), b"setup").unwrap();
        keep_words(&root, b"words").unwrap();
        keep_words(&root, b"newer words").unwrap();
        assert_eq!(kept_words(&root), Some(b"newer words".to_vec()));
        assert!(clear(&root) && !root.exists());

        let outside = scratch.path.join("outside");
        std::fs::create_dir(&outside).unwrap();
        std::fs::write(outside.join("mine.txt"), b"mine").unwrap();
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("notes.txt"), b"mine").unwrap();
        scratch.junction(&root.join("0123456789abcdef0123456789abcdef"), &outside);
        assert!(clear(&root));
        assert!(outside.join("mine.txt").exists() && root.join("notes.txt").exists());
        let linked = scratch.path.join("linked");
        scratch.junction(&linked, &outside);
        std::fs::write(outside.join("update.txt"), b"mine").unwrap();
        assert!(clear(&linked) && outside.join("update.txt").exists());
        assert_eq!(kept_words(&linked), None);
    }

    #[test]
    fn a_setup_in_use_keeps_its_folder_and_the_words() {
        let scratch = ScratchFolder::new("update_in_use");
        let root = scratch.path.join("update");
        let folder = make_waiting_folder(&root).unwrap();
        std::fs::write(folder.join("setup.exe"), b"setup").unwrap();
        keep_words(&root, b"words").unwrap();
        let held = HeldSetup::check(&folder.join("setup.exe"), &folder, 5, &sha256(b"setup")).unwrap();
        assert!(!clear(&root));
        assert!(folder.join("setup.exe").exists() && kept_words(&root).is_some());
        drop(held);
        assert!(clear(&root) && !root.exists());
    }
}
