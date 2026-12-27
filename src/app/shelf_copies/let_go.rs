//! Sending a copy that left the shelf to the Recycle Bin. Only a file that
//! lies right in Hexway's own folder goes, by the very name it has there: no
//! way round, no link, no short name and no stream reaches another file.

// -- Std Imports --
use std::io::ErrorKind;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

// -- Crate Imports --
use super::copy_mark;
use crate::config::LeftCopy;
use crate::platform::Recycling;

/// The attribute Windows sets on a link or a junction.
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// Whether `folder` is there and is no link to another.
pub(super) fn is_plain_folder(folder: &Path) -> bool {
    std::fs::symlink_metadata(folder).is_ok_and(|found| found.is_dir() && found.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0)
}

/// Whether two paths are written alike, whatever the case of their letters.
pub(in crate::app) fn alike(one: &Path, other: &Path) -> bool {
    one.to_string_lossy().to_lowercase() == other.to_string_lossy().to_lowercase()
}

/// The name `path` gives a file right in `folder`, by its words alone.
fn name_in<'a>(folder: &Path, path: &'a Path) -> Option<&'a str> {
    let name = path.file_name()?.to_str()?;
    let plain = !name.contains([':', '/', '\\']) && !name.ends_with(['.', ' ']);
    // Compared as written, so that nothing between the two is passed over.
    (folder.is_absolute() && plain && alike(path, &folder.join(name))).then_some(name)
}

/// Whether what is at `path` is a plain file right in `folder`, as the disk
/// has it.
fn is_own_file(folder: &Path, path: &Path, name: &str) -> bool {
    let is_file = std::fs::symlink_metadata(path).is_ok_and(|found| found.is_file() && found.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0);
    let (Ok(folder_at), Ok(file_at)) = (folder.canonicalize(), path.canonicalize()) else {
        return false;
    };
    is_file && is_plain_folder(folder) && alike(&file_at, &folder_at.join(name))
}

/// Send `copy` in `folder` to the Recycle Bin with `recycle`, if the file
/// there is still the one that left the shelf. Returns whether nothing is left
/// of it there, or never was.
pub(super) fn let_go(folder: &Path, copy: &LeftCopy, recycle: &mut dyn FnMut(&Path) -> Recycling) -> bool {
    let path = copy.path.as_path();
    let Some(name) = name_in(folder, path) else {
        return false;
    };
    if std::fs::symlink_metadata(path).is_err_and(|error| error.kind() == ErrorKind::NotFound) {
        return true;
    }
    let is_it = copy.mark.is_some() && copy.mark == copy_mark(path);
    is_it && is_own_file(folder, path, name) && recycle(path) != Recycling::Refused
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::copy_mark;
    use super::let_go;
    use crate::config::LeftCopy;
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::Recycling;
    use std::path::{Path, PathBuf};

    fn left(path: &Path) -> LeftCopy {
        LeftCopy { path: path.to_path_buf(), mark: copy_mark(path) }
    }

    /// What is sent of `path` in `folder`, and whether it is done with.
    fn sent(folder: &Path, path: &Path) -> (Vec<PathBuf>, bool) {
        let mut sent = Vec::new();
        let done = let_go(folder, &left(path), &mut |path| {
            sent.push(path.to_path_buf());
            Recycling::Recycled
        });
        (sent, done)
    }

    #[test]
    fn a_copy_of_the_folder_goes_and_one_gone_already_is_done_with() {
        let scratch = ScratchDirectory::new("shelf_let_go");
        let folder = scratch.path.join("shelf");
        std::fs::create_dir(&folder).expect("a folder");
        let copy = folder.join("photo (2).png");
        std::fs::write(&copy, b"p").expect("a copy");
        assert_eq!(sent(&folder, &copy), (vec![copy.clone()], true));
        assert_eq!(sent(&folder, &folder.join("gone.png")), (Vec::new(), true));
        let refused = let_go(&folder, &left(&copy), &mut |_| Recycling::Refused);
        assert!(!refused && copy.exists(), "one the bin does not take stays");
    }

    #[test]
    fn nothing_but_a_file_named_as_it_is_right_in_the_folder_is_ever_sent() {
        let scratch = ScratchDirectory::new("shelf_let_go_strict");
        let folder = scratch.path.join("shelf");
        std::fs::create_dir_all(folder.join("inside")).expect("folders");
        let beside = scratch.write("theirs.txt", b"theirs");
        for name in ["a.txt", "a long name of its own.txt", r"inside\b.txt"] {
            std::fs::write(folder.join(name), b"x").expect("a file");
        }
        let odd = [
            beside.clone(),
            folder.join(r"..\theirs.txt"),
            folder.join(r"inside\..\a.txt"),
            folder.join(r"inside\b.txt"),
            folder.join("inside"),
            folder.clone(),
            folder.join("a.txt."),
            folder.join("a.txt "),
            folder.join("a.txt:stream"),
            folder.join("a.txt::$DATA"),
            folder.join("ALONGN~1.TXT"),
            PathBuf::from(format!(r"\\?\{}\a.txt", folder.display())),
            PathBuf::from("a.txt"),
            PathBuf::from(format!("{}/./a.txt", folder.display())),
        ];
        for path in odd {
            assert!(sent(&folder, &path).0.is_empty(), "{}", path.display());
        }
        assert!(beside.exists() && sent(Path::new("shelf"), Path::new(r"shelf\a.txt")).0.is_empty());
    }

    #[test]
    fn a_file_that_is_not_the_one_that_left_or_that_nothing_marks_stays() {
        let scratch = ScratchDirectory::new("shelf_let_go_mark");
        let folder = scratch.path.join("shelf");
        std::fs::create_dir(&folder).expect("a folder");
        let copy = folder.join("a.txt");
        std::fs::write(&copy, b"one").expect("a copy");
        let mark = left(&copy);
        let sent = |copy: &LeftCopy| let_go(&folder, copy, &mut |path| panic!("sent {}", path.display()));
        assert!(!sent(&LeftCopy { mark: None, ..mark.clone() }));
        std::fs::remove_file(&copy).expect("deleted");
        std::fs::write(&copy, b"two").expect("another of its name");
        assert!(!sent(&mark) && copy.exists());
    }

    #[test]
    fn a_folder_that_is_a_link_or_a_link_in_it_leads_nowhere() {
        let scratch = ScratchDirectory::new("shelf_let_go_links");
        let (theirs, folder) = (scratch.path.join("theirs"), scratch.path.join("shelf"));
        std::fs::create_dir(&theirs).expect("a folder");
        std::fs::write(theirs.join("a.txt"), b"theirs").expect("a file");
        // Links need a right not every account has; a junction does not.
        let linked = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&folder).arg(&theirs).output().expect("run");
        assert!(linked.status.success(), "{linked:?}");
        assert!(sent(&folder, &folder.join("a.txt")).0.is_empty());
        std::fs::remove_dir(&folder).expect("the junction alone");
        assert!(theirs.join("a.txt").exists());
    }
}
