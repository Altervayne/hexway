//! Fetching from the web over HTTPS, through Windows' own HTTP client: a small
//! answer into memory, or a file of a known size onto the disk. The request
//! names Hexway and nothing else: no version, no cookie, no referrer. Every
//! call blocks, so it runs on a worker. Each network call has its own time limit,
//! and between two of them the caller is asked whether to stop: a limit on the
//! whole fetch, or on its pace, is the caller's.

// Submodules.
mod address;
mod request;

// -- Std Imports --
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_DISK_FULL, ERROR_DISK_QUOTA_EXCEEDED, ERROR_HANDLE_DISK_FULL};
use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;

// -- Crate Imports --
use self::address::Address;
use self::request::Answer;
use super::update_trust::REHEARSAL;

/// The largest answer `web_get_small` takes.
const MOST_SMALL_BYTES: usize = 64 * 1024;
const PIECE_BYTES: usize = 64 * 1024;

/// Asked between two network calls: whether the fetch ends here.
pub type Halt<'fetch> = &'fetch dyn Fn() -> bool;

/// Why nothing was fetched. A number is Windows' error code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebGetError {
    /// Not an address this build fetches from.
    BadAddress,
    /// The server was not reached or did not answer in time.
    NoNetwork(u32),
    /// The server did not prove who it is.
    NotSecure(u32),
    /// The server answered with an HTTP status other than 200.
    Status(u32),
    /// The proxy asks for a name and a password.
    ProxyPassword,
    /// The answer is longer than allowed, or than the size expected.
    TooLarge,
    /// The answer ended or stalled before its last byte.
    Cut,
    /// The caller asked for the end.
    Stopped,
    DiskFull,
    /// The file was not made or written.
    File(u32),
    /// Any other refusal.
    Failed(u32),
}

/// The answer at `address`, at most 64 KB.
pub fn web_get_small(address: &str, halt: Halt<'_>) -> Result<Vec<u8>, WebGetError> {
    small(&parsed(address, REHEARSAL)?, halt)
}

/// Fetch the file at `address`, exactly `size` bytes long, into a new file at
/// `path`. `received` follows the bytes written. The new file is removed when
/// the fetch fails; a file already there is left alone, and is a failure.
pub fn web_get_file(
    address: &str,
    path: &Path,
    size: u64,
    received: &AtomicU64,
    halt: Halt<'_>,
) -> Result<(), WebGetError> {
    file(&parsed(address, REHEARSAL)?, path, size, received, halt)
}

fn parsed(address: &str, plain_http: bool) -> Result<Address, WebGetError> {
    Address::parse(address, plain_http).ok_or(WebGetError::BadAddress)
}

fn small(address: &Address, halt: Halt<'_>) -> Result<Vec<u8>, WebGetError> {
    let answer = Answer::open(address, halt)?;
    let mut bytes = Vec::new();
    read_pieces(&answer, MOST_SMALL_BYTES as u64, halt, |piece| {
        bytes.extend_from_slice(piece);
        Ok(())
    })?;
    // A server that states its length and hangs up early is caught here.
    match answer.length() {
        Some(length) if length != bytes.len() as u64 => Err(WebGetError::Cut),
        _ => Ok(bytes),
    }
}

fn file(
    address: &Address,
    path: &Path,
    size: u64,
    received: &AtomicU64,
    halt: Halt<'_>,
) -> Result<(), WebGetError> {
    received.store(0, Ordering::Relaxed);
    let mut target = OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(path)
        .map_err(|error| file_error(&error))?;
    let fetched = (|| {
        // The whole room is taken first, so a full disk is known at once.
        target.set_len(size).map_err(|error| file_error(&error))?;
        let answer = Answer::open(address, halt)?;
        let total = read_pieces(&answer, size, halt, |piece| {
            target.write_all(piece).map_err(|error| file_error(&error))?;
            received.fetch_add(piece.len() as u64, Ordering::Relaxed);
            Ok(())
        })?;
        if total != size {
            return Err(WebGetError::Cut);
        }
        target.sync_all().map_err(|error| file_error(&error))
    })();
    drop(target);
    if fetched.is_err() {
        // Best-effort: what is left is refused by its size and hash.
        let _ = std::fs::remove_file(path);
    }
    fetched
}

/// Hand every piece of `answer` to `take` and return their total, refusing the
/// first byte past `most`.
fn read_pieces(
    answer: &Answer,
    most: u64,
    halt: Halt<'_>,
    mut take: impl FnMut(&[u8]) -> Result<(), WebGetError>,
) -> Result<u64, WebGetError> {
    if answer.length().is_some_and(|length| length > most) {
        return Err(WebGetError::TooLarge);
    }
    let mut piece = vec![0; PIECE_BYTES];
    let mut total = 0;
    loop {
        if halt() {
            return Err(WebGetError::Stopped);
        }
        let count = answer.read(&mut piece)?;
        if count == 0 {
            return Ok(total);
        }
        total += count as u64;
        if total > most {
            return Err(WebGetError::TooLarge);
        }
        take(&piece[..count])?;
    }
}

fn file_error(error: &io::Error) -> WebGetError {
    let code = error.raw_os_error().map_or(0, |code| code as u32);
    let full = [ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL, ERROR_DISK_QUOTA_EXCEEDED];
    if full.iter().any(|full| full.0 == code) { WebGetError::DiskFull } else { WebGetError::File(code) }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests;
