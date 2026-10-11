//! Pictures nothing uses, moved aside and back. A picture of the images
//! folder that no record, history step, backup or `config.ini` line names,
//! and that is older than a week, moves to `%LOCALAPPDATA%\Hexway\backups\images`
//! when the person asks, where Restore finds it again. Only a picture held
//! there for 30 days that nothing names is ever deleted, only while the
//! person acts, and always counted for the line that says so; Restore puts
//! every picture back before anything expires. A move writes a temporary
//! copy created exclusively, reads it back, gives it its name only while no
//! file has that name, then removes the original, so a picture is never in
//! neither place, never truncated under its own name, and nothing that
//! exists is ever replaced.

// -- Std Imports --
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

// -- Crate Imports --
use super::images::{image_names_in, is_image_name, write_once};

/// How long a moved picture waits to be restored before it may go.
const HELD_DAYS: u64 = 30;
/// How old a picture must be before it counts as unused: a picture just
/// picked may not be named by any record yet.
const FRESH_DAYS: u64 = 7;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const HELD_FOLDER_NAME: &str = "images";
/// What a copy on its way is named until it takes its own name.
const ON_ITS_WAY: &str = ".part";
/// The largest file read for the names it holds; `settings.ini` is capped
/// at 8 MB, so a backup never is larger.
const LARGEST_READ: u64 = 16 * 1024 * 1024;

/// Renames a file only while no file has the new name: the platform's
/// never-replace move, injected so `config` names no platform call.
pub type KeepingRename = fn(&Path, &Path) -> io::Result<()>;

/// `%LOCALAPPDATA%\Hexway\backups\images`.
pub fn default_held_images_folder() -> Option<PathBuf> {
    Some(
        super::hexway_folder("LOCALAPPDATA")?
            .join("backups")
            .join(HELD_FOLDER_NAME),
    )
}

/// The pictures a file names, read as bytes so any encoding of its ASCII
/// references is found; nothing for a file that is missing or too large.
fn image_names_in_file(path: &Path, names: &mut Vec<String>) {
    let readable = std::fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() <= LARGEST_READ);
    let Some(bytes) = readable.then(|| std::fs::read(path).ok()).flatten() else {
        return;
    };
    let narrow: Vec<u8> = bytes.into_iter().filter(|byte| *byte != 0).collect();
    image_names_in(&String::from_utf8_lossy(&narrow), names);
}

/// The pictures `place` names: a file's own, or for a folder those of each
/// file directly in it, such as the save points.
fn image_names_in_place(place: &Path, names: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(place) else {
        image_names_in_file(place, names);
        return;
    };
    for entry in entries.flatten() {
        image_names_in_file(&entry.path(), names);
    }
}

/// What removing unused pictures did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImageSweep {
    /// Pictures moved aside, by name.
    pub moved: Vec<String>,
    /// Pictures held longer than `HELD_DAYS` that nothing names, deleted.
    pub expired: usize,
    /// Unused pictures left where they are: newer than `FRESH_DAYS`, or
    /// one that could not be moved.
    pub kept: usize,
    /// Held pictures something names again, brought back first.
    pub healed: usize,
}

/// What restoring did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImageRestore {
    pub restored: usize,
    /// Held pictures past `HELD_DAYS` that another picture stood in the way
    /// of, deleted.
    pub expired: usize,
    /// Held pictures left where they are: another picture holds the name.
    pub kept: usize,
    /// Held pictures that could not be moved, left where they are and never
    /// deleted for it.
    pub failed: usize,
}

/// Bring back first every picture `held` keeps that `used` or one of
/// `places` names: one named while an earlier sweep ran, or left aside by a
/// quit between a move and its check. Then move every picture of `images`
/// that nothing names and that is older than `FRESH_DAYS` into `held`, and
/// delete what `held` kept past `HELD_DAYS` that nothing names. Only picture
/// names are touched; any other file stays.
pub fn remove_unused_images(
    images: &Path,
    held: &Path,
    (mut used, places): (Vec<String>, &[PathBuf]),
    (now, rename): (SystemTime, KeepingRename),
) -> io::Result<ImageSweep> {
    for place in places {
        image_names_in_place(place, &mut used);
    }
    let mut sweep = ImageSweep {
        healed: restore_images(images, held, Some(&used), (now, rename))?.restored,
        ..ImageSweep::default()
    };
    for (name, modified) in pictures_in(images)? {
        if used.contains(&name) {
            continue;
        }
        if !is_older_than(modified, now, FRESH_DAYS) {
            sweep.kept += 1;
            continue;
        }
        std::fs::create_dir_all(held)?;
        match move_picture(&images.join(&name), &held.join(&name), (now, rename)) {
            Ok(true) => sweep.moved.push(name),
            Ok(false) | Err(_) => sweep.kept += 1,
        }
    }
    sweep.expired = delete_expired(held, now, &used)?;
    Ok(sweep)
}

/// Put the pictures `held` keeps back into `images`, every one, or those of
/// `only`; then, when every one was asked for, delete what is left past
/// `HELD_DAYS` because another picture holds its name. A picture that could
/// not be moved stays.
pub fn restore_images(
    images: &Path,
    held: &Path,
    only: Option<&[String]>,
    (now, rename): (SystemTime, KeepingRename),
) -> io::Result<ImageRestore> {
    let mut restore = ImageRestore::default();
    let mut failed = Vec::new();
    for (name, _) in pictures_in(held)? {
        if only.is_some_and(|only| !only.contains(&name)) {
            continue;
        }
        std::fs::create_dir_all(images)?;
        match move_picture(&held.join(&name), &images.join(&name), (now, rename)) {
            Ok(true) => restore.restored += 1,
            Ok(false) => restore.kept += 1,
            Err(_) => failed.push(name),
        }
    }
    restore.failed = failed.len();
    if only.is_none() {
        restore.expired = delete_expired(held, now, &failed)?;
    }
    Ok(restore)
}

/// The pictures directly in `folder`, by name, with when each last changed;
/// none for a folder that does not exist.
fn pictures_in(folder: &Path) -> io::Result<Vec<(String, SystemTime)>> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut pictures = Vec::new();
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.is_file() && is_image_name(&name) {
            pictures.push((name, metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
        }
    }
    pictures.sort();
    Ok(pictures)
}

/// Delete the pictures `held` has kept longer than `HELD_DAYS` that `used`
/// does not name.
fn delete_expired(held: &Path, now: SystemTime, used: &[String]) -> io::Result<usize> {
    let mut deleted = 0;
    for (name, modified) in pictures_in(held)? {
        let named = used.contains(&name);
        if !named && is_older_than(modified, now, HELD_DAYS) && std::fs::remove_file(held.join(name)).is_ok() {
            deleted += 1;
        }
    }
    Ok(deleted)
}

/// Whether `modified` lies more than `days` before `now`. A time in the
/// future counts as new.
fn is_older_than(modified: SystemTime, now: SystemTime, days: u64) -> bool {
    now.duration_since(modified)
        .is_ok_and(|age| age > DAY * days as u32)
}

/// Move the picture `from` to `to`: a copy written beside `to` under a
/// temporary name and read back, renamed to `to` only while no file has that
/// name, then `from` removed. When `to` already holds the same bytes, only
/// `from` goes and `to` counts from now. Returns false, moving nothing, when
/// `to` holds other bytes.
fn move_picture(from: &Path, to: &Path, (now, rename): (SystemTime, KeepingRename)) -> io::Result<bool> {
    let bytes = std::fs::read(from)?;
    if to.exists() {
        return same_picture_there(from, to, &bytes, now);
    }
    let mut part = to.as_os_str().to_owned();
    part.push(ON_ITS_WAY);
    let part = PathBuf::from(part);
    let _ = std::fs::remove_file(&part);
    write_once(&part, &bytes)?;
    match rename(&part, to) {
        Ok(()) => {}
        Err(error) => {
            let _ = std::fs::remove_file(&part);
            if error.kind() == ErrorKind::AlreadyExists {
                return same_picture_there(from, to, &bytes, now);
            }
            return Err(error);
        }
    }
    std::fs::remove_file(from)?;
    Ok(true)
}

/// `to` already exists: when it holds `bytes`, `from` goes and `to` counts
/// from `now`; else nothing moves.
fn same_picture_there(from: &Path, to: &Path, bytes: &[u8], now: SystemTime) -> io::Result<bool> {
    if std::fs::read(to)? != bytes {
        return Ok(false);
    }
    std::fs::File::options().write(true).open(to)?.set_modified(now)?;
    std::fs::remove_file(from)?;
    Ok(true)
}

/// A never-replace rename from std alone, for tests: the name is checked
/// first, which a test folder no one else writes to makes enough.
#[cfg(test)]
pub(in crate::config) fn rename_for_tests(from: &Path, to: &Path) -> io::Result<()> {
    if to.exists() {
        return Err(io::Error::from(ErrorKind::AlreadyExists));
    }
    std::fs::rename(from, to)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        DAY, ImageRestore, ImageSweep, image_names_in, image_names_in_file, remove_unused_images,
        rename_for_tests, restore_images,
    };
    use crate::config::scratch::ScratchDirectory;
    use std::path::Path;
    use std::time::SystemTime;

    const USED: &str = "9f3c0a17e2b4d861.png";
    const UNUSED: &str = "0123456789abcdef.png";
    const FRESH: &str = "fedcba9876543210.png";
    const NEW: &str = "1111111111111111.png";

    fn age(path: &Path, days: u32) {
        let then = SystemTime::now() - DAY * days;
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(then)
            .unwrap();
    }

    #[test]
    fn an_old_held_picture_goes_only_when_nothing_names_it_and_is_counted() {
        let scratch = ScratchDirectory::new("held-images-named");
        let images = scratch.path.join("images");
        let held = scratch.path.join("held");
        std::fs::create_dir_all(&held).unwrap();
        for name in [USED, UNUSED] {
            std::fs::write(held.join(name), name.as_bytes()).unwrap();
            age(&held.join(name), 31);
        }
        // Another picture holds USED's name, so it cannot come back yet.
        std::fs::create_dir_all(&images).unwrap();
        std::fs::write(images.join(USED), b"another").unwrap();
        let used = vec![USED.to_owned()];
        let sweep = remove_unused_images(&images, &held, (used, &[]), (SystemTime::now(), rename_for_tests)).unwrap();
        assert_eq!((sweep.healed, sweep.expired), (0, 1));
        assert!(held.join(USED).exists(), "a held picture something names stays");
        assert!(!held.join(UNUSED).exists());
    }

    #[test]
    fn a_sweep_first_brings_back_every_held_picture_something_names() {
        let scratch = ScratchDirectory::new("held-images-heal");
        let images = scratch.path.join("images");
        let held = scratch.path.join("held");
        std::fs::create_dir_all(&held).unwrap();
        for name in [USED, UNUSED] {
            std::fs::write(held.join(name), name.as_bytes()).unwrap();
            age(&held.join(name), 3);
        }
        let backup = scratch.write("settings-1.ini", format!("icon = image:{FRESH}\n").as_bytes());
        std::fs::write(held.join(FRESH), FRESH.as_bytes()).unwrap();
        let used = vec![USED.to_owned()];
        let now = (SystemTime::now(), rename_for_tests as super::KeepingRename);
        let sweep = remove_unused_images(&images, &held, (used, &[backup]), now).unwrap();
        assert_eq!(sweep.healed, 2);
        assert!(sweep.moved.is_empty(), "a picture brought back is never moved again");
        assert_eq!(std::fs::read(images.join(USED)).unwrap(), USED.as_bytes());
        assert!(images.join(FRESH).exists(), "a backup names it");
        assert!(held.join(UNUSED).exists(), "nothing names it, so it stays aside");
        assert!(!held.join(USED).exists() && !held.join(FRESH).exists());
    }

    #[test]
    fn a_held_picture_that_cannot_come_back_is_never_deleted_for_it() {
        let scratch = ScratchDirectory::new("held-images-failed");
        let images = scratch.path.join("images");
        let held = scratch.path.join("held");
        std::fs::create_dir_all(&held).unwrap();
        std::fs::write(held.join(UNUSED), b"held").unwrap();
        age(&held.join(UNUSED), 45);
        // A folder under its name: the picture can be neither moved nor
        // compared.
        std::fs::create_dir_all(images.join(UNUSED)).unwrap();
        let restore = restore_images(&images, &held, None, (SystemTime::now(), rename_for_tests)).unwrap();
        assert_eq!((restore.restored, restore.failed, restore.expired), (0, 1, 0));
        assert_eq!(std::fs::read(held.join(UNUSED)).unwrap(), b"held");
    }

    #[test]
    fn a_picture_named_after_the_sweep_moved_it_comes_back_alone() {
        let scratch = ScratchDirectory::new("held-images-race");
        let images = scratch.path.join("images");
        let held = scratch.path.join("held");
        std::fs::create_dir_all(&images).unwrap();
        for name in [USED, UNUSED] {
            std::fs::write(images.join(name), name.as_bytes()).unwrap();
            age(&images.join(name), 40);
        }
        let now = (SystemTime::now(), rename_for_tests as super::KeepingRename);
        let sweep = remove_unused_images(&images, &held, (Vec::new(), &[]), now).unwrap();
        assert_eq!(sweep.moved.len(), 2);
        // A pick committed while the sweep ran names USED: it comes back.
        let named = [USED.to_owned()];
        let restore = restore_images(&images, &held, Some(&named), now).unwrap();
        assert_eq!(restore.restored, 1);
        assert!(images.join(USED).exists());
        assert!(held.join(UNUSED).exists());
        assert!(!held.join(format!("{USED}.part")).exists());
    }

    #[test]
    fn every_image_word_is_a_reference_and_nothing_else_is() {
        let mut names = Vec::new();
        image_names_in(
            "icon = image:9f3c0a17e2b4d861.png\nstart_button_icon=image:0123456789abcdef-2.png;\n\
             x = image:../9f3c0a17e2b4d861.png image:ABCDEF0123456789.png image:",
            &mut names,
        );
        assert_eq!(names, ["9f3c0a17e2b4d861.png", "0123456789abcdef-2.png"]);
    }

    #[test]
    fn a_reference_in_a_wide_file_is_found() {
        let scratch = ScratchDirectory::new("held-images-wide");
        let text = "[tile.1]\r\nicon = image:9f3c0a17e2b4d861.png\r\n";
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        let file = scratch.write("settings-1.ini", &bytes);
        let mut names = Vec::new();
        image_names_in_file(&file, &mut names);
        assert_eq!(names, [USED]);
    }

    #[test]
    fn only_old_pictures_nothing_names_move_and_restore_brings_them_back() {
        let scratch = ScratchDirectory::new("held-images-move");
        let images = scratch.path.join("images");
        let held = scratch.path.join("held");
        std::fs::create_dir_all(&images).unwrap();
        for name in [USED, UNUSED, FRESH, NEW, "notes.txt"] {
            std::fs::write(images.join(name), name.as_bytes()).unwrap();
        }
        // The backup names FRESH, which is old enough to go otherwise.
        for name in [USED, UNUSED, FRESH, "notes.txt"] {
            age(&images.join(name), 40);
        }
        let backups = scratch.path.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        std::fs::write(backups.join("settings-1.ini"), format!("icon = image:{FRESH}\n")).unwrap();
        let used = vec![USED.to_owned()];
        let places = [backups];
        let sweep = remove_unused_images(&images, &held, (used, &places), (SystemTime::now(), rename_for_tests)).unwrap();
        assert_eq!(
            sweep,
            ImageSweep {
                moved: vec![UNUSED.to_owned()],
                expired: 0,
                kept: 1,
                healed: 0
            }
        );
        assert!(images.join(USED).exists());
        assert!(images.join(FRESH).exists());
        assert!(images.join(NEW).exists());
        assert!(images.join("notes.txt").exists());
        assert!(!images.join(UNUSED).exists());
        assert_eq!(std::fs::read(held.join(UNUSED)).unwrap(), UNUSED.as_bytes());
        let restore = restore_images(&images, &held, None, (SystemTime::now(), rename_for_tests)).unwrap();
        assert_eq!(restore.restored, 1);
        assert_eq!(std::fs::read(images.join(UNUSED)).unwrap(), UNUSED.as_bytes());
        assert!(!held.join(UNUSED).exists());
    }

    #[test]
    fn a_held_picture_goes_only_after_thirty_days_and_never_replaces_another() {
        let scratch = ScratchDirectory::new("held-images-expire");
        let images = scratch.path.join("images");
        let held = scratch.path.join("held");
        std::fs::create_dir_all(&images).unwrap();
        std::fs::create_dir_all(&held).unwrap();
        std::fs::write(held.join(UNUSED), b"old").unwrap();
        age(&held.join(UNUSED), 31);
        std::fs::write(held.join(FRESH), b"held").unwrap();
        age(&held.join(FRESH), 29);
        std::fs::write(images.join(FRESH), b"another").unwrap();
        std::fs::write(held.join(NEW), b"held long").unwrap();
        age(&held.join(NEW), 31);
        std::fs::write(images.join(NEW), b"another again").unwrap();
        let restore = restore_images(&images, &held, None, (SystemTime::now(), rename_for_tests)).unwrap();
        assert_eq!(
            restore,
            ImageRestore {
                restored: 1,
                expired: 1,
                kept: 2,
                failed: 0
            }
        );
        // Restore brings even an old picture back before anything expires.
        assert!(images.join(UNUSED).exists());
        assert_eq!(std::fs::read(held.join(FRESH)).unwrap(), b"held");
        assert_eq!(std::fs::read(images.join(FRESH)).unwrap(), b"another");
        assert!(!held.join(NEW).exists(), "only an old picture another one stands in the way of goes");
        assert_eq!(std::fs::read(images.join(NEW)).unwrap(), b"another again");
    }

    #[test]
    fn a_missing_folder_moves_nothing_and_fails_nothing() {
        let scratch = ScratchDirectory::new("held-images-missing");
        let images = scratch.path.join("images");
        let held = scratch.path.join("held");
        let sweep = remove_unused_images(&images, &held, (Vec::new(), &[]), (SystemTime::now(), rename_for_tests)).unwrap();
        assert_eq!(sweep, ImageSweep::default());
        assert!(!held.exists());
    }
}
