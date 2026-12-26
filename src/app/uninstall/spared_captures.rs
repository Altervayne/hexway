//! Sending the data folders of Hexboard and Hexspan to the Recycle Bin
//! without the captures in them. Hexsnap once let its captures be saved there,
//! before the folder counted as a product's own, and a capture is never swept
//! with settings. A folder that holds none goes whole; one that does stays,
//! with the captures in it, and everything else in it goes. Neither product
//! writes a file named like a capture.

// -- Std Imports --
use std::io;
use std::path::Path;

// -- Crate Imports --
use super::system_hands::is_link;
use crate::platform::Recycling;
use crate::screen_tools::{EXPORT_PARTIAL_EXTENSION, FileKind};

/// Send `folder` with `recycle`, sparing the captures in it. `Recycled` when
/// nothing but them, and the folders they are in, is left. A folder,
/// or anything in it, that cannot be looked at is refused: what it holds is
/// not known.
pub(super) fn recycle_sparing_captures(folder: &Path, recycle: &mut dyn FnMut(&Path) -> Recycling) -> Recycling {
    match holds_captures(folder) {
        Ok(false) => recycle(folder),
        Ok(true) => match recycle_the_rest(folder, recycle) {
            Ok(true) => Recycling::Recycled,
            Ok(false) | Err(_) => Recycling::Refused,
        },
        // A name in the folder may be one no path reaches, while the folder is
        // there.
        Err(_) if is_gone(folder) => Recycling::Absent,
        Err(_) => Recycling::Refused,
    }
}

/// Whether nothing is at `folder` itself.
fn is_gone(folder: &Path) -> bool {
    std::fs::symlink_metadata(folder).is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}

/// Send everything in `folder` but its captures; whether all of it went.
fn recycle_the_rest(folder: &Path, recycle: &mut dyn FnMut(&Path) -> Recycling) -> io::Result<bool> {
    let mut all_went = true;
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            all_went = false;
            continue;
        };
        // A link is never followed, nor sent.
        let went = if is_link(&metadata) {
            false
        } else if metadata.is_dir() {
            recycle_sparing_captures(&path, recycle) != Recycling::Refused
        } else {
            is_capture(&path) || recycle(&path) != Recycling::Refused
        };
        all_went &= went;
    }
    Ok(all_went)
}

/// Whether a capture is in `folder`, or in a folder in it that is no link.
fn holds_captures(folder: &Path) -> io::Result<bool> {
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        let metadata = std::fs::symlink_metadata(&path)?;
        if is_link(&metadata) {
            continue;
        }
        if if metadata.is_dir() { holds_captures(&path)? } else { is_capture(&path) } {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the name of `file` ends as a capture's does, finished or not.
fn is_capture(file: &Path) -> bool {
    let kinds = [FileKind::Still, FileKind::Recording];
    let mut endings = kinds.iter().flat_map(|kind| [kind.extension(), kind.partial_extension()]).chain([EXPORT_PARTIAL_EXTENSION]);
    file.extension().is_some_and(|extension| endings.any(|ending| extension.eq_ignore_ascii_case(ending)))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::recycle_sparing_captures;
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::platform::Recycling;
    use std::path::{Path, PathBuf};

    /// Write `files` in a new `Hexboard` folder of `scratch`.
    fn hexboard(scratch: &ScratchFolder, files: &[&str]) -> PathBuf {
        let folder = scratch.path.join("Hexboard");
        for file in files {
            let path = folder.join(file);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("scratch");
            std::fs::write(path, file).expect("scratch");
        }
        folder
    }

    /// Delete in place of the Recycle Bin, noting what was sent.
    fn delete(path: &Path) -> Recycling {
        let gone = if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
        gone.map_or(Recycling::Refused, |()| Recycling::Recycled)
    }

    #[test]
    fn a_folder_with_no_capture_goes_whole_and_one_not_there_is_absent() {
        let scratch = ScratchFolder::new("spared_none");
        let folder = hexboard(&scratch, &["state.ini", "store/key.hbk", "store/items/00000000000000aa.hbi"]);
        let mut sent = Vec::new();
        let mut recycle = |path: &Path| {
            sent.push(path.to_path_buf());
            delete(path)
        };
        assert_eq!(recycle_sparing_captures(&folder, &mut recycle), Recycling::Recycled);
        assert_eq!(recycle_sparing_captures(&folder, &mut recycle), Recycling::Absent);
        assert_eq!(sent, [folder], "one piece in the Recycle Bin");
    }

    #[test]
    fn every_capture_stays_where_it_is_and_the_rest_goes() {
        let scratch = ScratchFolder::new("spared_captures");
        let captures = [
            "Screen.PNG",
            "Shots/Screen.png",
            "Shots/2026/Clip.mp4",
            "Shots/Clip.hexsnap-recording",
            "Shots/Clip.hexsnap-export",
            "store/Screen.hexsnap-partial",
        ];
        let own = ["state.ini", "backups/a.ini", "store/key.hbk", "store/items/00000000000000aa.hbi", "Shots/note.txt"];
        let folder = hexboard(&scratch, &[&captures[..], &own[..]].concat());
        assert_eq!(recycle_sparing_captures(&folder, &mut delete), Recycling::Recycled, "no setting is left");
        for capture in captures {
            assert_eq!(std::fs::read(folder.join(capture)).expect("stays"), capture.as_bytes());
        }
        for file in own {
            assert!(!folder.join(file).exists(), "{file}");
        }
        assert!(!folder.join("backups").exists());
    }

    #[test]
    fn what_the_recycle_bin_refuses_beside_a_capture_is_said() {
        let scratch = ScratchFolder::new("spared_refused");
        let folder = hexboard(&scratch, &["state.ini", "Screen.png"]);
        assert_eq!(recycle_sparing_captures(&folder, &mut |_: &Path| Recycling::Refused), Recycling::Refused);
        assert!(folder.join("state.ini").exists() && folder.join("Screen.png").exists());
    }

    #[test]
    fn a_name_no_path_reaches_is_not_an_absent_folder_at_any_depth() {
        for (name, inside) in [("spared_unreached", "note."), ("spared_unreached_below", r"store\note.")] {
            let scratch = ScratchFolder::new(name);
            let folder = hexboard(&scratch, &["state.ini", "Screen.png", "store/key.hbk"]);
            // Only the verbatim form keeps the last dot.
            let odd = format!(r"\\?\{}\{inside}", folder.display());
            std::fs::write(&odd, "odd").expect("scratch");
            let result = recycle_sparing_captures(&folder, &mut delete);
            let (kept, history) = (std::fs::read(&odd), folder.join("store").join("key.hbk").exists());
            std::fs::remove_file(&odd).expect("scratch");
            assert_eq!((result, history), (Recycling::Refused, true), "{inside}: the history is still there");
            assert_eq!(kept.expect("there"), b"odd");
        }
        let scratch = ScratchFolder::new("spared_gone");
        let gone = scratch.path.join("Hexboard");
        assert_eq!(recycle_sparing_captures(&gone, &mut delete), Recycling::Absent);
    }
}
