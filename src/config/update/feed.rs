//! `update.txt`, the file a release publishes. Its first line is the
//! signature, the 64 bytes of an ECDSA P-256 signature (r then s) in base64.
//! Every byte after that line is signed, as it stands:
//!
//! ```text
//! hexway-update 1
//! serial = 12
//! version = 1.4.1
//! date = 2026-12-27
//! size = 4194304
//! sha256 = <64 hex digits>
//! notes =
//! Fixed
//! - A line of the notes.
//! ```
//!
//! The notes are UTF-8 plain text, headings and bullets, each bullet led by
//! `- `. A key this version does not know is passed over. Reading takes two
//! steps: `SignedUpdate::split` takes the signature off, and only the
//! `VerifiedUpdate` that a signature check hands back can be parsed.

// -- Crate Imports --
use super::version::UpdateVersion;
use crate::calendar::CivilDate;
use crate::config::bundle::decode_base64;
#[cfg(test)]
use crate::config::bundle::encode_base64;

/// The largest `update.txt` read.
pub const MOST_UPDATE_BYTES: usize = 64 * 1024;
/// The largest Setup a release may name.
pub const MOST_SETUP_BYTES: u64 = 200 * 1024 * 1024;
/// The length of the signature.
pub const UPDATE_SIGNATURE_BYTES: usize = 64;

const FIRST_LINE: &str = "hexway-update 1";
const KEYS: [&str; 5] = ["serial", "version", "date", "size", "sha256"];
const NOTES_KEY: &str = "notes";

/// Why an `update.txt` is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateRefused {
    TooLarge,
    /// The first line is not a signature.
    NoSignature,
    NotText,
    ControlCharacter,
    /// The signed part does not open with the word this version reads.
    FirstLine,
    /// A line above the notes that is no `key = value`.
    BadLine,
    Missing(&'static str),
    Doubled(&'static str),
    Bad(&'static str),
}

/// A file split in two, its signature not yet checked.
#[derive(Debug)]
pub struct SignedUpdate<'file> {
    signature: [u8; UPDATE_SIGNATURE_BYTES],
    signed: &'file [u8],
}

/// Signed bytes whose signature a check accepted.
#[derive(Debug)]
pub struct VerifiedUpdate<'file>(&'file [u8]);

impl<'file> SignedUpdate<'file> {
    pub fn split(file: &'file [u8]) -> Result<SignedUpdate<'file>, UpdateRefused> {
        if file.len() > MOST_UPDATE_BYTES {
            return Err(UpdateRefused::TooLarge);
        }
        let end = file.iter().position(|byte| *byte == b'\n').ok_or(UpdateRefused::NoSignature)?;
        let signature = std::str::from_utf8(&file[..end])
            .ok()
            .and_then(decode_base64)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or(UpdateRefused::NoSignature)?;
        Ok(SignedUpdate { signature, signed: &file[end + 1..] })
    }

    /// The signed bytes, when `check` says the signature is theirs. `check`
    /// is given the bytes, then the signature.
    pub fn verified(
        self,
        check: impl FnOnce(&[u8], &[u8; UPDATE_SIGNATURE_BYTES]) -> bool,
    ) -> Option<VerifiedUpdate<'file>> {
        check(self.signed, &self.signature).then_some(VerifiedUpdate(self.signed))
    }
}

/// What a release says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateNotice {
    /// Only ever grows from one release to the next.
    pub serial: u64,
    pub version: UpdateVersion,
    /// `YYYY-MM-DD`.
    pub date: String,
    /// Setup's length in bytes.
    pub size: u64,
    pub sha256: [u8; 32],
    /// Lines ended by `\n`, with no blank line at either end.
    pub notes: String,
}

impl UpdateNotice {
    pub fn parse(verified: VerifiedUpdate<'_>) -> Result<UpdateNotice, UpdateRefused> {
        let text = std::str::from_utf8(verified.0).map_err(|_| UpdateRefused::NotText)?;
        let lines: Vec<&str> = text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)).collect();
        if lines.iter().any(|line| line.chars().any(char::is_control)) {
            return Err(UpdateRefused::ControlCharacter);
        }
        let mut lines = lines.into_iter();
        if lines.next() != Some(FIRST_LINE) {
            return Err(UpdateRefused::FirstLine);
        }
        let mut values: [Option<&str>; KEYS.len()] = [None; KEYS.len()];
        let mut has_notes = false;
        for line in lines.by_ref() {
            if line.trim().is_empty() {
                continue;
            }
            let (key, value) = line.split_once('=').ok_or(UpdateRefused::BadLine)?;
            let (key, value) = (key.trim(), value.trim());
            if key == NOTES_KEY {
                if !value.is_empty() {
                    return Err(UpdateRefused::Bad(NOTES_KEY));
                }
                has_notes = true;
                break;
            }
            if let Some(index) = KEYS.iter().position(|known| *known == key) {
                if values[index].replace(value).is_some() {
                    return Err(UpdateRefused::Doubled(KEYS[index]));
                }
            }
        }
        if !has_notes {
            return Err(UpdateRefused::Missing(NOTES_KEY));
        }
        let [serial, version, date, size, sha256] = std::array::from_fn(|index| {
            values[index].ok_or(UpdateRefused::Missing(KEYS[index]))
        });
        let notes = lines.collect::<Vec<_>>().join("\n");
        Ok(UpdateNotice {
            serial: number(serial?).ok_or(UpdateRefused::Bad("serial"))?,
            version: UpdateVersion::parse(version?).ok_or(UpdateRefused::Bad("version"))?,
            date: day(date?).ok_or(UpdateRefused::Bad("date"))?,
            size: number(size?)
                .filter(|size| (1..=MOST_SETUP_BYTES).contains(size))
                .ok_or(UpdateRefused::Bad("size"))?,
            sha256: hash(sha256?).ok_or(UpdateRefused::Bad("sha256"))?,
            notes: notes.trim_matches('\n').to_owned(),
        })
    }

    /// The bytes to sign for this release, as `sign-release.ps1` writes them.
    #[cfg(test)]
    pub fn body(&self) -> Vec<u8> {
        let hash: String = self.sha256.iter().map(|byte| format!("{byte:02x}")).collect();
        format!(
            "{FIRST_LINE}\nserial = {}\nversion = {}\ndate = {}\nsize = {}\nsha256 = {hash}\n{NOTES_KEY} =\n{}\n",
            self.serial, self.version, self.date, self.size, self.notes
        )
        .into_bytes()
    }
}

/// The `update.txt` of `body` and its signature.
#[cfg(test)]
pub fn signed_update(signature: &[u8; UPDATE_SIGNATURE_BYTES], body: &[u8]) -> Vec<u8> {
    let mut file = encode_base64(signature).into_bytes();
    file.push(b'\n');
    file.extend_from_slice(body);
    file
}

/// Digits alone.
fn number(text: &str) -> Option<u64> {
    text.bytes().all(|byte| byte.is_ascii_digit()).then(|| text.parse().ok())?
}

/// A day of the calendar, written `YYYY-MM-DD`.
fn day(text: &str) -> Option<String> {
    let mut parts = text.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || [year.len(), month.len(), day.len()] != [4, 2, 2] {
        return None;
    }
    CivilDate::new(
        i32::try_from(number(year)?).ok()?,
        u8::try_from(number(month)?).ok()?,
        u8::try_from(number(day)?).ok()?,
    )?;
    Some(text.to_owned())
}

fn hash(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut hash = [0; 32];
    for (index, byte) in hash.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(hash)
}

// #########
// # Tests #
// #########

#[cfg(test)]
#[path = "feed_tests.rs"]
mod tests;
