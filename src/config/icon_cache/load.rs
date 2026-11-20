//! Reading the pack's index: the header, then each entry head, stepping over
//! the pixels without reading them. A missing or unreadable file, a bad magic,
//! version or header, reads as an empty pack. An entry whose head fails its
//! checksum or whose facts do not hold together is stepped over, by whichever
//! of its byte length and its size leads to an intact head; when neither
//! does, or its pixels run past the end of the file, the read ends there,
//! since nothing after it can be found again.

// -- Std Imports --
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

// -- Crate Imports --
use super::format::{EntryHead, HEAD_BYTES, HEADER_BYTES, PackEnvironment, decode_head, decode_header};
use super::pack::{IconPack, IndexEntry, PixelHome};

const TEMPORARY_PREFIX: &str = "icons.";
const TEMPORARY_SUFFIX: &str = ".tmp";
/// How long another process's temporary file is left alone: it may still be
/// writing its save.
const TEMPORARY_GRACE: Duration = Duration::from_secs(10 * 60);

impl IconPack {
    /// The pack at `path`, for icons drawn under `environment`. Temporary
    /// files a cut save left beside it are removed first.
    pub fn load(path: PathBuf, environment: PackEnvironment) -> IconPack {
        if let Some(folder) = path.parent() {
            remove_leftover_temporaries(folder, SystemTime::now());
        }
        let mut pack = IconPack::empty(path, environment);
        let Ok(file) = File::open(&pack.path) else {
            return pack;
        };
        if let Some((written, entries)) = read_index(file) {
            pack.written_environment = written;
            pack.entries = entries;
        }
        pack
    }
}

/// The temporary file this process writes a save to, beside the pack.
pub(super) fn temporary_path(folder: &Path) -> PathBuf {
    folder.join(format!("{TEMPORARY_PREFIX}{}{TEMPORARY_SUFFIX}", std::process::id()))
}

/// Remove every `icons.<pid>.tmp` in `folder` of another process, last
/// written more than `TEMPORARY_GRACE` before `now`. A file that will not go
/// is left for the next load.
fn remove_leftover_temporaries(folder: &Path, now: SystemTime) {
    let Ok(listing) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in listing.flatten() {
        let name = entry.file_name();
        let process = name
            .to_str()
            .and_then(|name| name.strip_prefix(TEMPORARY_PREFIX)?.strip_suffix(TEMPORARY_SUFFIX))
            .filter(|process| !process.is_empty() && process.bytes().all(|byte| byte.is_ascii_digit()));
        let Some(process) = process else {
            continue;
        };
        if process.parse::<u32>().ok() == Some(std::process::id()) {
            continue;
        }
        let is_stale = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| now.duration_since(modified).is_ok_and(|age| age > TEMPORARY_GRACE));
        if is_stale {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// The environment the pack was written under and its index, or `None` when
/// the header is not one this build reads.
fn read_index(file: File) -> Option<(PackEnvironment, HashMap<u64, IndexEntry>)> {
    let file_length = file.metadata().ok()?.len();
    let mut reader = BufReader::new(file);
    let mut header = [0; HEADER_BYTES as usize];
    reader.read_exact(&mut header).ok()?;
    let header = decode_header(&header)?;
    let mut reader = HeadReader { reader, position: Some(HEADER_BYTES) };
    // Each entry takes at least its head, so a count the file cannot hold is
    // a damaged header.
    if u64::from(header.entry_count) * HEAD_BYTES > file_length.saturating_sub(HEADER_BYTES) {
        return None;
    }
    let mut entries = HashMap::new();
    let mut next = reader.head_at(HEADER_BYTES);
    for index in 0..header.entry_count {
        let (Some(head), Some(pixels_at)) = (next, reader.position) else {
            break;
        };
        let is_last = index + 1 == header.entry_count;
        let size_length = (!head.intact).then_some(head.size_length);
        // The head after this one, or `None` when the read ends here.
        let mut stepped = None;
        for length in [Some(head.byte_length), size_length].into_iter().flatten() {
            if length > file_length.saturating_sub(pixels_at) {
                continue;
            }
            if is_last {
                stepped = Some(None);
                break;
            }
            let following = reader.head_at(pixels_at + length);
            // A damaged head's length is trusted only when it leads to an
            // intact head.
            if head.intact || following.is_some_and(|following| following.intact) {
                stepped = Some(following);
                break;
            }
        }
        let Some(following) = stepped else {
            break;
        };
        if let Some(facts) = head.facts {
            entries.entry(head.key).or_insert(IndexEntry { facts, home: PixelHome::Packed { offset: pixels_at } });
        }
        next = following;
    }
    Some((header.environment, entries))
}

/// Entry heads read at chosen offsets, stepping within the read buffer when
/// it can.
struct HeadReader {
    reader: BufReader<File>,
    /// Where the reader stands; `None` after a failed read, so the next one
    /// seeks from the start of the file.
    position: Option<u64>,
}

impl HeadReader {
    /// The head at `offset`, or `None` when it cannot be read whole. The
    /// reader is left at the pixels after it.
    fn head_at(&mut self, offset: u64) -> Option<EntryHead> {
        let read = self.read_head(offset);
        self.position = read.as_ref().map(|_| offset + HEAD_BYTES);
        decode_head(&read?)
    }

    fn read_head(&mut self, offset: u64) -> Option<[u8; HEAD_BYTES as usize]> {
        match self.position {
            Some(position) => {
                let step = i64::try_from(offset).ok()? - i64::try_from(position).ok()?;
                self.reader.seek_relative(step).ok()?;
            }
            None => {
                self.reader.seek(SeekFrom::Start(offset)).ok()?;
            }
        }
        let mut head = [0; HEAD_BYTES as usize];
        self.reader.read_exact(&mut head).ok()?;
        Some(head)
    }
}
