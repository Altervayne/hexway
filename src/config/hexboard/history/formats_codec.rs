//! The formats of one copy, the plain form of an item's content: one tagged
//! record each. A format this build does not know is passed over; an item's
//! file is never rewritten, so nothing is lost by it.

// -- Std Imports --
use std::ops::Range;

// -- Crate Imports --
use super::tagged::{Malformed, array, push, records, text};

const TAG_TEXT: u16 = 1;
const TAG_HTML: u16 = 2;
const TAG_RTF: u16 = 3;
const TAG_PNG: u16 = 4;
const TAG_FILES: u16 = 5;
/// The record of one file, inside those of `TAG_FILES`.
const TAG_FILE: u16 = 1;

/// One format of a copy. Its `Debug` form gives sizes only, as a file's does.
#[derive(Clone, PartialEq, Eq)]
pub enum StoredFormat {
    Text(String),
    /// The whole HTML document, and the bytes of it that were copied.
    Html { document: String, fragment: Range<usize> },
    Rtf(Vec<u8>),
    Png(Vec<u8>),
    Files(Vec<StoredFile>),
}

/// A copied file, as it was when it was copied.
#[derive(Clone, PartialEq, Eq)]
pub struct StoredFile {
    /// In UTF-16, as Windows gave it.
    pub path: Vec<u16>,
    pub directory: bool,
    pub bytes: u64,
}

impl std::fmt::Debug for StoredFormat {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (name, size) = match self {
            StoredFormat::Text(text) => ("Text", text.len()),
            StoredFormat::Html { document, .. } => ("Html", document.len()),
            StoredFormat::Rtf(bytes) => ("Rtf", bytes.len()),
            StoredFormat::Png(bytes) => ("Png", bytes.len()),
            StoredFormat::Files(files) => ("Files", files.len()),
        };
        write!(formatter, "{name}({size})")
    }
}

impl std::fmt::Debug for StoredFile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "StoredFile({} units, {} bytes)", self.path.len(), self.bytes)
    }
}

pub(super) fn encode(formats: &[StoredFormat]) -> Result<Vec<u8>, Malformed> {
    let mut out = Vec::new();
    for format in formats {
        match format {
            StoredFormat::Text(text) => push(&mut out, TAG_TEXT, text.as_bytes())?,
            StoredFormat::Html { document, fragment } => {
                document.get(fragment.clone()).ok_or(Malformed)?;
                let mut value = Vec::with_capacity(document.len().saturating_add(16));
                value.extend((fragment.start as u64).to_le_bytes());
                value.extend((fragment.end as u64).to_le_bytes());
                value.extend_from_slice(document.as_bytes());
                push(&mut out, TAG_HTML, &value)?;
            }
            StoredFormat::Rtf(bytes) => push(&mut out, TAG_RTF, bytes)?,
            StoredFormat::Png(bytes) => push(&mut out, TAG_PNG, bytes)?,
            StoredFormat::Files(files) => push(&mut out, TAG_FILES, &encode_files(files)?)?,
        }
    }
    Ok(out)
}

fn encode_files(files: &[StoredFile]) -> Result<Vec<u8>, Malformed> {
    let mut out = Vec::new();
    for file in files {
        let mut value = vec![u8::from(file.directory)];
        value.extend(file.bytes.to_le_bytes());
        value.extend(file.path.iter().flat_map(|unit| unit.to_le_bytes()));
        push(&mut out, TAG_FILE, &value)?;
    }
    Ok(out)
}

pub(super) fn decode(bytes: &[u8]) -> Result<Vec<StoredFormat>, Malformed> {
    let mut formats = Vec::new();
    for (tag, value) in records(bytes)? {
        formats.push(match tag {
            TAG_TEXT => StoredFormat::Text(text(value)?),
            TAG_HTML => decode_html(value)?,
            TAG_RTF => StoredFormat::Rtf(value.to_vec()),
            TAG_PNG => StoredFormat::Png(value.to_vec()),
            TAG_FILES => StoredFormat::Files(decode_files(value)?),
            _ => continue,
        });
    }
    Ok(formats)
}

fn decode_html(value: &[u8]) -> Result<StoredFormat, Malformed> {
    let (start, rest) = value.split_at_checked(8).ok_or(Malformed)?;
    let (end, document) = rest.split_at_checked(8).ok_or(Malformed)?;
    let offset = |bytes| usize::try_from(u64::from_le_bytes(array(bytes)?)).map_err(|_| Malformed);
    let (fragment, document) = (offset(start)?..offset(end)?, text(document)?);
    document.get(fragment.clone()).ok_or(Malformed)?;
    Ok(StoredFormat::Html { document, fragment })
}

fn decode_files(value: &[u8]) -> Result<Vec<StoredFile>, Malformed> {
    let mut files = Vec::new();
    for (tag, value) in records(value)? {
        if tag != TAG_FILE {
            continue;
        }
        let (directory, rest) = value.split_first().ok_or(Malformed)?;
        let (bytes, path) = rest.split_at_checked(8).ok_or(Malformed)?;
        if path.len() % 2 != 0 {
            return Err(Malformed);
        }
        files.push(StoredFile {
            path: path.chunks_exact(2).map(|unit| u16::from_le_bytes([unit[0], unit[1]])).collect(),
            directory: *directory != 0,
            bytes: u64::from_le_bytes(array(bytes)?),
        });
    }
    Ok(files)
}
