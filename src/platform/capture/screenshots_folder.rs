//! The folders captures are saved to when the person has chosen none: the
//! Screenshots known folder for stills, and a folder named by the caller in
//! the Videos known folder for recordings. Only these defaults are created;
//! a folder the person chose is never made here or anywhere else. Windows
//! names the folders, never the environment.

// -- Std Imports --
use std::path::{Component, Path, PathBuf};

// -- Windows Imports --
use windows::Win32::UI::Shell::{FOLDERID_Screenshots, FOLDERID_Videos, KF_FLAG_CREATE, KF_FLAG_DONT_VERIFY};

// -- Crate Imports --
use super::super::install::known_folder_with;

/// The Screenshots folder, made by the shell when it is missing.
pub fn default_screenshots_folder() -> Option<PathBuf> {
    known_folder_with(&FOLDERID_Screenshots, KF_FLAG_CREATE)
}

/// The folder `name` (one bare name, such as "Screen Recordings") in the
/// Videos folder, made when it is missing.
#[cfg_attr(test, expect(dead_code, reason = "a test never makes a folder in the real Videos folder"))]
pub fn default_recordings_folder(name: &str) -> Option<PathBuf> {
    let folder = inside(&known_folder_with(&FOLDERID_Videos, KF_FLAG_CREATE)?, name)?;
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder)
}

/// Where the Screenshots folder is, made or not, for the settings to show.
pub fn shown_screenshots_folder() -> Option<PathBuf> {
    known_folder_with(&FOLDERID_Screenshots, KF_FLAG_DONT_VERIFY)
}

/// Where the folder `name` in the Videos folder is, made or not, for the
/// settings to show.
pub fn shown_recordings_folder(name: &str) -> Option<PathBuf> {
    inside(&known_folder_with(&FOLDERID_Videos, KF_FLAG_DONT_VERIFY)?, name)
}

/// The folder `name` in the Videos folder when it is there; neither is
/// made.
pub fn existing_recordings_folder(name: &str) -> Option<PathBuf> {
    let folder = inside(&known_folder_with(&FOLDERID_Videos, KF_FLAG_DONT_VERIFY)?, name)?;
    folder.is_dir().then_some(folder)
}

/// `name` inside `parent`, only when `name` is a single plain name.
fn inside(parent: &Path, name: &str) -> Option<PathBuf> {
    let mut parts = Path::new(name).components();
    let single = matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None));
    let usable = !name.ends_with(['.', ' ']) && !name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*']);
    (single && usable).then(|| parent.join(name))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::inside;
    use std::path::Path;

    #[test]
    fn the_recordings_folder_is_one_plain_name_inside_videos() {
        let videos = Path::new(r"C:\Users\x\Videos");
        assert_eq!(inside(videos, "Screen Recordings"), Some(videos.join("Screen Recordings")));
        assert_eq!(inside(videos, "Enregistrements d'\u{e9}cran"), Some(videos.join("Enregistrements d'\u{e9}cran")));
        for hostile in ["", "..", ".", "a\\b", "a/b", "C:", "C:\\x", "\\\\server\\share", "name.", "name ", "a:b", "a*b"] {
            assert_eq!(inside(videos, hostile), None, "{hostile:?}");
        }
    }
}
