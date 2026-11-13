//! Payloads no entry names, adopted back as entries. With the payload
//! written before its record, and a removed id's tombstone kept until its
//! files are gone, such a file comes only from an add that crashed after
//! its payload: a capture the person never cleared. So once it is a day
//! old, and an existing store read cleanly, it becomes an entry again
//! rather than being swept (a store that is not there was deleted by the
//! person, and one just set aside is not known yet): an image as a
//! clipboard-only screenshot (its size from the PNG header, its mode not
//! known, so `region`), kept text as a text entry with its counts. Its time
//! is the second its id names. A file that does not read as either is left
//! where it is.

// -- Std Imports --
use std::io::Read;
use std::path::Path;

// -- Crate Imports --
use super::entry::{EntryBody, HistoryEntry, Payload, Screenshot, TEXT_KEPT_MOST_BYTES, TextRead};
use super::entry_id::EntryId;
use super::payload_folder;
use super::removal::files_by_id;
use super::spool::{DAY, is_older_than};
use crate::config::CaptureMode;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const PNG_HEADER_CHUNK: &[u8] = b"IHDR";

/// The entries the store in `folder` gets back from payloads that `known`
/// does not hold, each older than a day at `now`.
pub(super) fn orphans(folder: &Path, known: impl Fn(&EntryId) -> bool, now: i64) -> Vec<HistoryEntry> {
    let mut adopted: Vec<HistoryEntry> = Vec::new();
    for (id, rest, path) in files_by_id(&payload_folder(folder)) {
        let taken = known(&id) || adopted.iter().any(|entry| entry.id == id);
        if taken || !is_older_than(&path, DAY, now) {
            continue;
        }
        let Some(created) = id.instant() else {
            continue;
        };
        let body = match rest.as_str() {
            ".png" => image_body(&path),
            ".txt" => text_body(&path),
            _ => None,
        };
        if let Some(body) = body {
            adopted.push(HistoryEntry { id, created, body });
        }
    }
    adopted
}

/// A clipboard-only screenshot of the PNG at `path`.
fn image_body(path: &Path) -> Option<EntryBody> {
    let mut head = [0u8; 24];
    let mut file = std::fs::File::open(path).ok()?;
    file.read_exact(&mut head).ok()?;
    let (width, height) = png_size(&head)?;
    let bytes = file.metadata().ok()?.len();
    Some(EntryBody::Screenshot(Screenshot {
        mode: CaptureMode::Region,
        width,
        height,
        file: None,
        payload: Some(Payload::Kept { bytes }),
        edited: None,
        thumb_rev: 0,
    }))
}

/// The size a PNG's first 24 bytes give: the signature, then the header
/// chunk's length, name, width and height.
pub(super) fn png_size(head: &[u8; 24]) -> Option<(u32, u32)> {
    let shaped = head.starts_with(PNG_SIGNATURE) && &head[12..16] == PNG_HEADER_CHUNK;
    let number = |at: usize| u32::from_be_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    shaped.then(|| (number(16), number(20)))
}

/// A text entry for the kept text at `path`, kept still.
fn text_body(path: &Path) -> Option<EntryBody> {
    let fits = std::fs::metadata(path).ok()?.len() <= TEXT_KEPT_MOST_BYTES as u64;
    let text = fits.then(|| std::fs::read_to_string(path).ok())??;
    let (read, _) = TextRead::of(&text, true);
    Some(EntryBody::Text(read))
}
