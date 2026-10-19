//! The account picture the Windows Start menu and sign-in screen show. Windows
//! keeps it ready-made: the account's key under `AccountPicture\Users` names a
//! square file for each of several sizes. The smallest at or above the box is
//! read (else the largest), opened by its path (the files are hidden and are
//! never listed), refused on a network path or over 8 MB, and decoded for the
//! exact box. No picture, the `UseDefaultTile` policy, or a file that cannot
//! be used gives none, and Start shows its glyph. A stamp of the file (its
//! path, length and last write) tells a change at the next open. Blocking:
//! the imagery worker reads it. No path is ever printed.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::time::SystemTime;

// -- Crate Imports --
use crate::platform::registry_read::{Hive, dword, text};
use super::user_sid::current_user_sid;
use crate::platform::path_probe::is_network_path;
use crate::platform::{ImagePixels, PictureRefusal, decode_art};

/// The sizes Windows keeps, in pixels.
const STORED_SIDES: [u32; 11] = [32, 40, 48, 64, 96, 192, 208, 240, 424, 448, 1080];
/// The largest file read.
const MOST_BYTES: u64 = 8 * 1024 * 1024;
const PICTURES_KEY: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AccountPicture\\Users\\";
const POLICY_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer";

/// What tells a picture apart from the one read before: its file, its length
/// and when it was written. Memory only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureStamp {
    path: PathBuf,
    length: u64,
    written: Option<SystemTime>,
}

/// The stamp of the picture a box `side` pixels across shows, or `None` when
/// no picture shows.
pub fn account_picture_stamp(side: u32) -> Option<PictureStamp> {
    let path = picture_path(side)?;
    let metadata = std::fs::metadata(&path).ok().filter(|metadata| metadata.is_file())?;
    Some(PictureStamp {
        path,
        length: metadata.len(),
        written: metadata.modified().ok(),
    })
}

/// The account picture decoded to cover a box of `size` pixels.
pub fn read_account_picture(size: (u32, u32)) -> Result<ImagePixels, PictureRefusal> {
    let path = picture_path(size.0.max(size.1)).ok_or(PictureRefusal::Unreadable)?;
    let metadata = std::fs::metadata(&path).map_err(|_| PictureRefusal::Unreadable)?;
    if !metadata.is_file() {
        return Err(PictureRefusal::Unreadable);
    }
    if metadata.len() > MOST_BYTES {
        return Err(PictureRefusal::TooLarge);
    }
    let bytes = std::fs::read(&path).map_err(|_| PictureRefusal::Unreadable)?;
    decode_art(&bytes, size)
}

/// The file of the size a box `side` pixels across reads, when there is a
/// usable one.
fn picture_path(side: u32) -> Option<PathBuf> {
    if dword(Hive::Machine, POLICY_KEY, "UseDefaultTile").is_some_and(|value| value != 0) {
        return None;
    }
    let key = format!("{PICTURES_KEY}{}", current_user_sid()?);
    let stored: Vec<(u32, String)> = STORED_SIDES
        .iter()
        .filter_map(|stored| Some((*stored, text(Hive::Machine, &key, &format!("Image{stored}"))?)))
        .collect();
    let sides: Vec<u32> = stored.iter().map(|(stored, _)| *stored).collect();
    let chosen = chosen_side(&sides, side)?;
    let (_, path) = stored.into_iter().find(|(stored, _)| *stored == chosen)?;
    usable_path(&path)
}

/// A path that may be opened: a full local path.
fn usable_path(text: &str) -> Option<PathBuf> {
    let text = text.trim();
    if text.is_empty() || is_network_path(text) || !Path::new(text).is_absolute() {
        return None;
    }
    Some(PathBuf::from(text))
}

/// The stored size a box `side` pixels across reads: the smallest at or
/// above it, so a picture is never scaled up while a larger one exists, else
/// the largest.
fn chosen_side(stored: &[u32], side: u32) -> Option<u32> {
    let above = stored.iter().copied().filter(|stored| *stored >= side).min();
    above.or_else(|| stored.iter().copied().max())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{STORED_SIDES, chosen_side};

    #[test]
    fn the_smallest_size_at_or_above_the_box_is_read() {
        let every = &STORED_SIDES;
        // A 28 DIP box at 100, 125, 150, 200 and 300 percent.
        assert_eq!(chosen_side(every, 28), Some(32));
        assert_eq!(chosen_side(every, 35), Some(40));
        assert_eq!(chosen_side(every, 42), Some(48));
        assert_eq!(chosen_side(every, 56), Some(64));
        assert_eq!(chosen_side(every, 84), Some(96));
        assert_eq!(chosen_side(every, 32), Some(32));
        assert_eq!(chosen_side(&[32, 48], 2000), Some(48));
        assert_eq!(chosen_side(&[96, 40], 41), Some(96));
        assert_eq!(chosen_side(&[], 28), None);
    }
}
