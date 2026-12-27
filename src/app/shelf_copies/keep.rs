//! One file copied into the folder: under a name of no meaning until it is
//! whole and on the disk, then under its own, or the first free one after it.
//! What it says of the web comes along, so Windows still warns of it. A file
//! its program still writes is waited for, and one that changed as it was read
//! is read again: a copy is of one moment, or is not kept.

// -- Std Imports --
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, SystemTime};

// -- Crate Imports --
use super::let_go::is_plain_folder;
use crate::config::ShelfRecord;
use crate::platform::{HeldFile, ZONE_STREAM, rename_never_replacing};

/// The largest file that is copied.
pub(in crate::app) const LARGEST_COPY: u64 = 1024 * 1024 * 1024;
const PIECE: usize = 1024 * 1024;
/// How often a file its program still holds or writes is tried, and how far
/// apart.
const ATTEMPTS: u32 = 10;
const PAUSE: Duration = Duration::from_millis(300);
/// How long a path in the folder may be, for programs that take no longer
/// ones, and what is left of a name at least.
const LONGEST_PATH: usize = 250;
const SHORTEST_NAME: usize = 40;
/// How many names are tried.
const MOST_NAMES: u32 = 10_000;
/// The ending of a copy on its way.
const PARTIAL: &str = ".hexway-partial";
/// Other programs may read a copy on its way, and neither write nor delete it.
const SHARE_READ: u32 = 0x1;

/// What became of a file to copy.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::app) enum Copied {
    /// The copy, whole.
    Kept(PathBuf),
    /// It is a folder, which is not copied.
    Folder,
    TooLarge,
    /// Nothing is there any more.
    Gone,
    Failed,
}

/// What a copy goes by.
pub(super) struct Rules<'a> {
    /// The largest file that is copied.
    pub(super) largest: u64,
    /// Whether a copy, there or not, has the name of a path in the folder.
    pub(super) named: &'a dyn Fn(&Path) -> bool,
    /// Whether to give up.
    pub(super) over: &'a dyn Fn() -> bool,
}

/// Copy the file at `path` into `folder`, read from `held` where it is.
pub(super) fn keep(folder: &Path, (path, held): (&Path, Option<HeldFile>), rules: &Rules<'_>) -> Copied {
    let mut held = match held.map_or_else(|| take_again(path, rules), Ok) {
        Ok(held) => held,
        Err(error) => match std::fs::metadata(path) {
            Ok(found) if found.is_dir() => return Copied::Folder,
            Err(missing) if missing.kind() == ErrorKind::NotFound => return Copied::Gone,
            _ => return failed(&error),
        },
    };
    let mut why = io::Error::from(ErrorKind::ResourceBusy);
    for attempt in 0..ATTEMPTS {
        if attempt > 0 {
            if (rules.over)() {
                break;
            }
            thread::sleep(PAUSE);
        }
        match copy(folder, &mut held, rules) {
            Ok(Some(copied)) => return copied,
            Ok(None) => {}
            // Another Hexway may have cleared it away on its way.
            Err(error) if error.kind() == ErrorKind::NotFound => why = error,
            Err(error) => return failed(&error),
        }
    }
    failed(&why)
}

fn failed(error: &io::Error) -> Copied {
    eprintln!("hexway: a file for the shelf could not be copied: {error}");
    Copied::Failed
}

/// Hold the file at `path`, which its program may not let anyone read yet.
fn take_again(path: &Path, rules: &Rules<'_>) -> io::Result<HeldFile> {
    let mut taken = HeldFile::take(path);
    for _ in 1..ATTEMPTS {
        let worth_it = taken.as_ref().is_err_and(|error| error.kind() != ErrorKind::NotFound) && !path.is_dir();
        if !worth_it || (rules.over)() {
            break;
        }
        thread::sleep(PAUSE);
        taken = HeldFile::take(path);
    }
    taken
}

/// Delete what a Hexway that ended half way left in `folder`: ours by its
/// name, and of no use. One still being written cannot be deleted.
pub(super) fn clear_partials(folder: &Path) {
    let entries = is_plain_folder(folder).then(|| std::fs::read_dir(folder).ok()).flatten();
    for entry in entries.into_iter().flatten().flatten() {
        let is_ours = entry.file_name().to_str().is_some_and(is_partial) && entry.file_type().is_ok_and(|kind| kind.is_file());
        if is_ours && let Err(error) = std::fs::remove_file(entry.path()) {
            eprintln!("hexway: a copy left half way stays in the shelf's folder: {error}");
        }
    }
}

fn is_partial(name: &str) -> bool {
    let number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    name.strip_suffix(PARTIAL).and_then(|name| name.split_once('-')).is_some_and(|(process, count)| number(process) && number(count))
}

/// A copy on its way, deleted unless it is finished.
struct Partial {
    path: PathBuf,
    finished: bool,
}

impl Drop for Partial {
    fn drop(&mut self) {
        if !self.finished {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

impl Partial {
    /// A new file in `folder`, of a name no other has.
    fn begin(folder: &Path) -> io::Result<(Partial, File)> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        loop {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = folder.join(format!("{}-{number}{PARTIAL}", std::process::id()));
            match OpenOptions::new().write(true).create_new(true).share_mode(SHARE_READ).open(&path) {
                Ok(file) => return Ok((Partial { path, finished: false }, file)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
    }
}

/// The size of `file` and when it was last written, while no program has it
/// open to write: until then neither says that it is whole.
fn settled(held: &HeldFile) -> io::Result<Option<(u64, SystemTime)>> {
    if held.is_being_written() {
        return Ok(None);
    }
    let found = held.file.metadata()?;
    Ok(Some((found.len(), found.modified()?)))
}

/// Copy `held` as it is now. `None` when its program is not done with it.
fn copy(folder: &Path, held: &mut HeldFile, rules: &Rules<'_>) -> io::Result<Option<Copied>> {
    if held.file.metadata()?.len() > rules.largest {
        return Ok(Some(Copied::TooLarge));
    }
    let Some(before) = settled(held)? else {
        return Ok(None);
    };
    std::fs::create_dir_all(folder)?;
    if !is_plain_folder(folder) {
        return Err(ErrorKind::NotADirectory.into());
    }
    // The file closes before the partial that deletes it drops.
    let (mut partial, mut target) = Partial::begin(folder)?;
    held.file.seek(SeekFrom::Start(0))?;
    let (mut piece, mut length) = (vec![0; PIECE], 0);
    loop {
        if (rules.over)() {
            return Err(ErrorKind::Interrupted.into());
        }
        let read = match held.file.read(&mut piece) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        length += read as u64;
        // It grew since it was looked at.
        if length > before.0 {
            return Ok(None);
        }
        target.write_all(&piece[..read])?;
    }
    if length != before.0 || settled(held)? != Some(before) {
        return Ok(None);
    }
    held.look_for_zone();
    if let Some(zone) = &held.zone {
        let mut stream = partial.path.as_os_str().to_owned();
        stream.push(ZONE_STREAM);
        std::fs::write(&stream, zone)?;
    }
    let _ = target.set_modified(before.1);
    // It may soon be the only one.
    target.sync_all()?;
    drop(target);
    let copy = name_copy(folder, (&partial.path, &held.path), rules)?;
    partial.finished = true;
    Ok(Some(Copied::Kept(copy)))
}

/// Give the copy at `partial` the name of `original`, or the first free one
/// after it.
fn name_copy(folder: &Path, (partial, original): (&Path, &Path), rules: &Rules<'_>) -> io::Result<PathBuf> {
    let room = LONGEST_PATH.saturating_sub(units(&folder.to_string_lossy()) + 1).max(SHORTEST_NAME);
    for number in 1..=MOST_NAMES {
        let named = folder.join(numbered(original, number, room));
        if !ShelfRecord::holds(&named) {
            return Err(ErrorKind::InvalidInput.into());
        }
        if (rules.named)(&named) {
            continue;
        }
        match rename_never_replacing(partial, &named) {
            Ok(()) => return Ok(named),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The name of `original` as its copy `number` has it, no longer than `room`:
/// its ending stays.
fn numbered(original: &Path, number: u32, room: usize) -> String {
    let part = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let (mut stem, ending) = (part(original.file_stem()), part(original.extension()));
    let mut end = if number > 1 { format!(" ({number})") } else { String::new() };
    if !ending.is_empty() {
        end = format!("{end}.{ending}");
    }
    while units(&stem) + units(&end) > room && units(&stem) > 1 {
        stem.pop();
    }
    format!("{stem}{end}")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Copied, LARGEST_COPY, Rules, keep, numbered};
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::{HeldFile, ZONE_STREAM};
    use std::path::{Path, PathBuf};

    fn rules(largest: u64) -> Rules<'static> {
        Rules { largest, named: &|_| false, over: &|| false }
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder).map_or_else(|_| Vec::new(), |entries| entries.map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned()).collect());
        names.sort();
        names
    }

    fn kept(folder: &Path, path: &Path, held: Option<HeldFile>) -> PathBuf {
        match keep(folder, (path, held), &rules(LARGEST_COPY)) {
            Copied::Kept(copy) => copy,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_file_deleted_right_after_the_drop_is_kept_whole_with_its_name_and_its_mark() {
        let scratch = ScratchDirectory::new("shelf_copy");
        let folder = scratch.path.join("shelf");
        let content: Vec<u8> = (0..2_500_000u32).map(|index| (index % 251) as u8).collect();
        for (round, name) in ["photo.png", "photo (2).png", "photo (3).png"].into_iter().enumerate() {
            let path = scratch.write("photo.png", &content);
            let stream = format!("{}{ZONE_STREAM}", path.display());
            std::fs::write(&stream, b"ZoneId=3").expect("a mark");
            let held = HeldFile::take(&path).expect("held");
            std::fs::remove_file(&path).expect("the browser deletes it");
            let copy = kept(&folder, &path, Some(held));
            assert_eq!(copy, folder.join(name), "{round}");
            assert!(std::fs::read(&copy).expect("read") == content, "{round}");
            assert_eq!(std::fs::read(format!("{}{ZONE_STREAM}", copy.display())).expect("its mark"), b"ZoneId=3");
        }
        assert_eq!(names(&folder), ["photo (2).png", "photo (3).png", "photo.png"], "nothing half done is left");
    }

    #[test]
    fn a_file_that_could_not_be_held_is_read_by_its_path_and_a_folder_or_a_missing_one_is_said() {
        let scratch = ScratchDirectory::new("shelf_copy_unheld");
        let folder = scratch.path.join("shelf");
        let path = scratch.write("a.txt", b"a");
        assert_eq!(kept(&folder, &path, None), folder.join("a.txt"));
        assert!(path.exists(), "the original is left alone");
        let inside = scratch.path.join("inside");
        std::fs::create_dir(&inside).expect("a folder");
        let ask = |path: &Path| keep(&folder, (path, None), &rules(LARGEST_COPY));
        assert_eq!((ask(&inside), ask(&scratch.path.join("gone"))), (Copied::Folder, Copied::Gone));
    }

    #[test]
    fn one_too_large_one_given_up_and_one_with_nowhere_to_go_leave_nothing_behind() {
        let scratch = ScratchDirectory::new("shelf_copy_refused");
        let folder = scratch.path.join("shelf");
        let path = scratch.write("a.txt", b"four");
        assert_eq!(keep(&folder, (&path, None), &rules(3)), Copied::TooLarge);
        assert!(matches!(keep(&folder, (&path, None), &rules(4)), Copied::Kept(_)));
        assert_eq!(keep(&folder, (&path, None), &Rules { over: &|| true, ..rules(4) }), Copied::Failed);
        assert_eq!(names(&folder), ["a.txt"]);
        let taken = scratch.write("taken", b"a file where the folder would be");
        assert_eq!(keep(&taken, (&path, None), &rules(4)), Copied::Failed);
        assert_eq!(std::fs::read(&path).expect("read"), b"four");
    }

    #[test]
    fn a_number_goes_before_the_ending_and_a_long_name_gives_way_before_it() {
        let named = |name: &str, number| numbered(Path::new(name), number, 40);
        assert_eq!((named("a.tar.gz", 1), named("a.tar.gz", 2)), ("a.tar.gz".to_owned(), "a.tar (2).gz".to_owned()));
        assert_eq!((named("notes", 3), named(".env", 2)), ("notes (3)".to_owned(), ".env (2)".to_owned()));
        let long = named(&format!("{}.jpeg", "n".repeat(200)), 12);
        assert!(long.ends_with("n (12).jpeg") && long.len() == 40, "{long}");
    }
}
