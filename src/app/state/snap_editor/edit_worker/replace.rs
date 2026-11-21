//! A replace in steps: the bytes go to a partial file beside the target
//! once the volume has room and the partial's identity is read (`stage`),
//! then the partial replaces the target in one step while that is still the
//! file it was known to be (`swap`). Between the two a history entry may
//! learn of the file to come. A refused or failed replace leaves the target
//! whole and takes the partial away.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::super::super::screen_tool::snap_save::partial_with_room;
use super::{Expected, Mismatch, WriteFailure, Written, current, look};
use crate::platform::{FileIdentity, FileLook, find_by_file_id, free_space, replace_file};

/// Whether the file found `now` is still the one `expected`: the same
/// size, last write and id on the same volume. A file gone may have moved,
/// which `moved` finds by its id. A volume that keeps no file id (FAT,
/// exFAT) is judged by its size and last write alone.
pub(in crate::app::state::snap_editor) fn guard(
    expected: Expected,
    now: FileLook<FileIdentity>,
    moved: impl FnOnce([u8; 16]) -> Option<PathBuf>,
) -> Result<(), Mismatch> {
    let same = |known: &FileIdentity, now: &FileIdentity| {
        (known.size, known.written, known.volume, known.id) == (now.size, now.written, now.volume, now.id)
    };
    match (expected, now) {
        (Expected::Unchecked, _) => Err(Mismatch::Unchecked),
        (Expected::Missing, _) => Err(Mismatch::Missing),
        (Expected::Known(known), FileLook::Found(now)) if same(&known, &now) => Ok(()),
        (Expected::Known(_), FileLook::Found(_)) => Err(Mismatch::Changed),
        (Expected::Known(known), FileLook::Absent) => Err(known.id.and_then(moved).map_or(Mismatch::Missing, Mismatch::Moved)),
        (Expected::Known(_), FileLook::NotReady | FileLook::Refused(_)) => Err(Mismatch::Unchecked),
    }
}

/// Where the file with `id`, once at `target`, is now on its volume.
fn moved_to(target: &Path, id: [u8; 16]) -> Option<PathBuf> {
    let hint = target.ancestors().find(|folder| folder.is_dir())?;
    match find_by_file_id(hint, id) {
        FileLook::Found(path) => Some(path),
        FileLook::Absent | FileLook::NotReady | FileLook::Refused(_) => None,
    }
}

/// Write `bytes` to a partial file beside `target`, read its identity, and
/// let it replace `target` while that is still `expected`. The check and
/// the replace are two calls: a write by another program in the moment
/// between them is replaced, a window as narrow as the rename itself.
pub(in crate::app::state::snap_editor) fn replace_through_partial(
    target: &Path,
    expected: Option<Expected>,
    bytes: &[u8],
) -> Result<Written, WriteFailure> {
    let (partial, identity) = stage(target, bytes)?;
    swap(&partial, target, expected)?;
    Ok(Written { path: target.to_path_buf(), identity })
}

/// Write `bytes` to a partial file beside `target` and read what it is.
pub(in crate::app::state::snap_editor) fn stage(target: &Path, bytes: &[u8]) -> Result<(PathBuf, Expected), WriteFailure> {
    let (Some(folder), Some(stem)) = (target.parent(), target.file_stem()) else {
        return Err(WriteFailure::Refused(Mismatch::NoFolder));
    };
    if !folder.is_dir() {
        return Err(WriteFailure::Refused(Mismatch::NoFolder));
    }
    let partial = partial_with_room(folder, &stem.to_string_lossy(), bytes, free_space(folder)).map_err(WriteFailure::Save)?;
    let identity = look(&partial);
    Ok((partial, identity))
}

/// Whether `target` is still `expected`; `None` when the person chose it
/// in the Save dialog, which asked.
pub(in crate::app::state::snap_editor) fn check(target: &Path, expected: Option<Expected>) -> Result<(), WriteFailure> {
    let checked = expected.map_or(Ok(()), |expected| guard(expected, current(target), |id| moved_to(target, id)));
    checked.map_err(WriteFailure::Refused)
}

/// Let `partial` replace `target` while that is still `expected`; on any
/// refusal the partial goes and `target` stays as it was.
pub(in crate::app::state::snap_editor) fn swap(partial: &Path, target: &Path, expected: Option<Expected>) -> Result<(), WriteFailure> {
    let replaced = check(target, expected).and_then(|()| replace_file(partial, target).map_err(WriteFailure::Replace));
    if replaced.is_err() {
        drop_partial(partial);
    }
    replaced
}

/// Take away a partial file that replaces nothing.
pub(in crate::app::state::snap_editor) fn drop_partial(partial: &Path) {
    if let Err(error) = std::fs::remove_file(partial) {
        eprintln!("hexway: the partial file {} was not removed: {error}", partial.display());
    }
}
