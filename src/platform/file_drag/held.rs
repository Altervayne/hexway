//! Files that lie where programs delete theirs later, as a browser or an
//! archive program does with what is dragged out of it. Such a file is held
//! open from the moment it is named: its program may delete it any time after,
//! and what it holds can still be read. Nothing here writes, moves or deletes
//! a file.

// -- Std Imports --
use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, ERROR_SHARING_VIOLATION, HANDLE};
use windows::Win32::Storage::FileSystem::{FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_SHARE_DELETE, FILE_SHARE_READ, ReOpenFile};
use windows::core::HRESULT;

/// Other programs may read, write and delete the file meanwhile.
const SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
/// Where Windows writes that a file came from the web, beside its content.
pub const ZONE_STREAM: &str = ":Zone.Identifier";
/// The most of that mark that is read: it is a few short lines.
const LONGEST_ZONE: u64 = 64 * 1024;
/// How many files of one drop or paste are held at most.
const MOST_HELD: usize = 50;
/// How long holding them may take, looked at after each: the person's drop
/// waits for it.
const HOLD_WITHIN: Duration = Duration::from_millis(200);

// What opening a stream fails with where there is none, or where the disk
// knows no streams.
const ERROR_FILE_NOT_FOUND: i32 = 2;
const ERROR_INVALID_NAME: i32 = 123;

/// Where programs put files they delete later: the temp folder by the name
/// programs are given for it, which may be a short one, and by its whole one.
pub fn temporary_folders() -> Vec<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").map(|folder| PathBuf::from(folder).join("temp"));
    std::iter::once(std::env::temp_dir()).chain(local).collect()
}

/// Whether one of `paths` lies in one of `folders`, by its name alone.
pub fn any_lies_in(paths: &[PathBuf], folders: &[PathBuf]) -> bool {
    let parts = |path: &Path| path.components().map(|part| part.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
    let folders: Vec<_> = folders.iter().map(|folder| parts(folder)).filter(|folder| !folder.is_empty()).collect();
    paths.iter().map(|path| parts(path)).any(|path| folders.iter().any(|folder| path.len() > folder.len() && path.starts_with(folder)))
}

/// A file held open, and what Windows says of where it came from.
#[derive(Debug)]
pub struct HeldFile {
    pub path: PathBuf,
    pub file: File,
    /// The mark of a file from the web, as it is written.
    pub zone: Option<Vec<u8>>,
}

impl HeldFile {
    /// Hold the file at `path`; a folder is refused.
    pub fn take(path: &Path) -> io::Result<HeldFile> {
        let file = open(path)?;
        if !file.metadata()?.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(HeldFile { path: path.to_path_buf(), file, zone: zone_of(path)? })
    }

    /// Read the mark again where there was none: a program may write it last.
    pub fn look_for_zone(&mut self) {
        if self.zone.is_none() {
            self.zone = zone_of(&self.path).ok().flatten();
        }
    }

    /// Whether some program has the file open to write.
    pub fn is_being_written(&self) -> bool {
        let handle = HANDLE(self.file.as_raw_handle());
        // SAFETY: the file is open while it is borrowed. The second handle to
        // it lets no one write, so it is refused while anyone can, and is
        // closed once, here.
        let opened = unsafe {
            ReOpenFile(handle, FILE_GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_DELETE, FILE_FLAGS_AND_ATTRIBUTES(0))
                .and_then(|alone| CloseHandle(alone))
        };
        opened.is_err_and(|error| error.code() == HRESULT::from_win32(ERROR_SHARING_VIOLATION.0))
    }
}

fn open(path: &Path) -> io::Result<File> {
    OpenOptions::new().read(true).share_mode(SHARE_ALL).open(path)
}

/// What Windows says of where the file at `path` came from.
fn zone_of(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let mut stream = path.as_os_str().to_owned();
    stream.push(ZONE_STREAM);
    match open(Path::new(&stream)) {
        Ok(stream) => {
            let mut zone = Vec::new();
            stream.take(LONGEST_ZONE).read_to_end(&mut zone)?;
            Ok(Some(zone))
        }
        Err(error) if matches!(error.raw_os_error(), Some(ERROR_FILE_NOT_FOUND | ERROR_INVALID_NAME)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Hold those of `paths` that lie in one of `folders` and can be opened now,
/// for a moment at most: the rest are the copying worker's to open.
pub fn hold_files_in(paths: &[PathBuf], folders: &[PathBuf]) -> Vec<HeldFile> {
    hold_within(paths, folders, HOLD_WITHIN)
}

fn hold_within(paths: &[PathBuf], folders: &[PathBuf], limit: Duration) -> Vec<HeldFile> {
    let began = Instant::now();
    let theirs = paths.iter().filter(|path| any_lies_in(std::slice::from_ref(path), folders)).take(MOST_HELD);
    let in_time = theirs.enumerate().take_while(|(index, _)| *index == 0 || began.elapsed() < limit);
    in_time.filter_map(|(_, path)| HeldFile::take(path).ok()).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HeldFile, ZONE_STREAM, any_lies_in, hold_files_in, hold_within};
    use crate::config::scratch::ScratchDirectory;
    use std::io::Read;
    use std::path::PathBuf;
    use std::time::Duration;

    #[test]
    fn a_file_in_the_temp_folder_is_told_apart_by_its_name_in_either_case() {
        let folders = ["C:\\Users\\LONGNA~1\\AppData\\Local\\Temp\\", "C:\\Users\\long name\\AppData\\Local\\Temp"].map(PathBuf::from);
        let lies = |path: &str| any_lies_in(&[PathBuf::from(path)], &folders);
        assert!(lies("C:\\Users\\LONGNA~1\\AppData\\Local\\Temp\\7zO1\\plan.pdf") && lies("c:\\users\\Long Name\\appdata\\local\\temp\\a"));
        for elsewhere in ["C:\\Users\\long name\\AppData\\Local\\Temp", "C:\\Users\\long name\\AppData\\Local\\Temporary\\a", "D:\\Temp\\a.txt"] {
            assert!(!lies(elsewhere), "{elsewhere}");
        }
    }

    #[test]
    fn a_held_file_can_be_deleted_by_its_program_and_still_reads_whole() {
        let scratch = ScratchDirectory::new("held_file");
        let path = scratch.write("photo.png", b"the picture");
        std::fs::write(format!("{}{ZONE_STREAM}", path.display()), b"[ZoneTransfer]\r\nZoneId=3\r\n").expect("a mark");
        let mut held = HeldFile::take(&path).expect("held");
        std::fs::remove_file(&path).expect("its program is not refused");
        assert!(!path.exists());
        let mut read = Vec::new();
        held.file.read_to_end(&mut read).expect("read");
        assert_eq!((read.as_slice(), held.zone.as_deref()), (&b"the picture"[..], Some(&b"[ZoneTransfer]\r\nZoneId=3\r\n"[..])));
    }

    #[test]
    fn a_file_is_being_written_while_a_program_can_write_it_and_not_while_one_reads_it() {
        let scratch = ScratchDirectory::new("held_written");
        let path = scratch.path.join("half.bin");
        let writer = std::fs::File::create(&path).expect("theirs");
        let held = HeldFile::take(&path).expect("held");
        assert!(held.is_being_written(), "whether it writes now or not");
        drop(writer);
        let _reader = std::fs::File::open(&path).expect("read");
        assert!(!held.is_being_written());
        std::fs::remove_file(&path).expect("deleted");
        assert!(!held.is_being_written(), "nor once it is gone");
    }

    #[test]
    fn holding_files_stops_once_it_took_its_time() {
        let scratch = ScratchDirectory::new("held_in_time");
        let paths = ["a", "b", "c"].map(|name| scratch.write(name, b"x"));
        let held = |limit| hold_within(&paths, std::slice::from_ref(&scratch.path), limit).len();
        assert_eq!((held(Duration::ZERO), held(Duration::from_secs(60))), (1, 3), "looked at after each file");
    }

    #[test]
    fn only_files_of_the_folders_are_held_and_no_folder_is() {
        let scratch = ScratchDirectory::new("held_files");
        let (inside, beside) = (scratch.write("a.txt", b"a"), scratch.write("b.txt", b"b"));
        let temp = scratch.path.join("Temp");
        std::fs::create_dir_all(temp.join("folder")).expect("folders");
        std::fs::rename(&inside, temp.join("a.txt")).expect("moved");
        let paths = [temp.join("a.txt"), temp.join("folder"), temp.join("gone.txt"), beside];
        let held = hold_files_in(&paths, std::slice::from_ref(&temp));
        assert_eq!(held.iter().map(|held| (&held.path, held.zone.is_none())).collect::<Vec<_>>(), [(&paths[0], true)]);
    }
}
