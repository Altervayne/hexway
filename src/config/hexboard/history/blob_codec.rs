//! An item's file, `items\<id>.hbi`: the letters `HXBI`, a 16-bit version,
//! the sealed lengths of the three parts (32, 32 and 64 bits), then the parts:
//! the header (the thumbnail's sealed length in 32 bits, then the item's
//! fields), the thumbnail (none when its length is 0) and the content. Each part opens alone, so a list reads headers and a paste
//! reads only the content. A part's context is the letters, the version, the
//! item's id and which part it is, so a part does not open in another's place
//! or under another name. The lengths are believed only when they add up to
//! the file's own.

// -- Std Imports --
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

// -- Crate Imports --
use super::outcome::{BlobError, StoreError};
use super::sealer::Sealer;

const MAGIC: &[u8; 4] = b"HXBI";
const VERSION: u16 = 1;
const PREFIX_BYTES: usize = 22;
/// The most sealed bytes of each part: far past what the history keeps, and
/// what bounds the memory a file can ask for.
const MOST_HEADER: u64 = 1024 * 1024;
const MOST_THUMBNAIL: u64 = 16 * 1024 * 1024;
const MOST_CONTENT: u64 = 512 * 1024 * 1024;

/// A part of an item's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Header = 1,
    Thumbnail = 2,
    Content = 3,
}

/// The parts of an item, not sealed yet.
pub(super) struct PlainParts<'a> {
    pub(super) header: &'a [u8],
    pub(super) thumbnail: Option<&'a [u8]>,
    pub(super) content: &'a [u8],
}

fn context(id: u64, part: Part) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend(id.to_le_bytes());
    bytes.push(part as u8);
    bytes
}

/// The bytes of the file of the item `id`.
pub(super) fn encode(id: u64, parts: &PlainParts<'_>, sealer: &dyn Sealer) -> Result<Vec<u8>, StoreError> {
    let within = |bytes: &[u8], most: u64| if bytes.len() as u64 <= most { Ok(()) } else { Err(StoreError::TooLarge) };
    let thumbnail = match parts.thumbnail {
        Some(bytes) => sealer.seal(bytes, &context(id, Part::Thumbnail))?,
        None => Vec::new(),
    };
    within(&thumbnail, MOST_THUMBNAIL)?;
    // Sealed, so a thumbnail taken out of the file is noticed.
    let header = [&(thumbnail.len() as u32).to_le_bytes()[..], parts.header].concat();
    let header = sealer.seal(&header, &context(id, Part::Header))?;
    within(&header, MOST_HEADER)?;
    within(parts.content, MOST_CONTENT)?;
    let content = sealer.seal(parts.content, &context(id, Part::Content))?;
    within(&content, MOST_CONTENT)?;

    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    // Both are under their caps, far below 32 bits.
    out.extend((header.len() as u32).to_le_bytes());
    out.extend((thumbnail.len() as u32).to_le_bytes());
    out.extend((content.len() as u64).to_le_bytes());
    out.extend(header);
    out.extend(thumbnail);
    out.extend(content);
    Ok(out)
}

/// The sealed length of each part of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Lengths {
    header: u64,
    thumbnail: u64,
    content: u64,
}

impl Lengths {
    /// The lengths `stated` gives, the prefix after the version; `None` when
    /// they do not add up to `file` bytes or one passes its cap.
    pub(super) fn read(stated: &[u8; 16], file: u64) -> Option<Lengths> {
        let word = |at: usize| u32::from_le_bytes([stated[at], stated[at + 1], stated[at + 2], stated[at + 3]]);
        let (header, thumbnail) = (u64::from(word(0)), u64::from(word(4)));
        let content = u64::from(word(8)) | u64::from(word(12)) << 32;
        let total = (PREFIX_BYTES as u64).checked_add(header)?.checked_add(thumbnail)?.checked_add(content)?;
        let within = header <= MOST_HEADER && thumbnail <= MOST_THUMBNAIL && content <= MOST_CONTENT;
        (total == file && within).then_some(Lengths { header, thumbnail, content })
    }
}

/// An item's file, open, its lengths checked.
pub(super) struct BlobFile {
    file: File,
    lengths: Lengths,
}

impl BlobFile {
    pub(super) fn open(path: &Path) -> Result<BlobFile, BlobError> {
        let mut file = File::open(path).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => BlobError::Missing,
            _ => BlobError::Unreadable(error),
        })?;
        let length = file.metadata().map_err(BlobError::Unreadable)?.len();
        let mut start = [0; 6];
        // The version is judged first: a newer file may lay out the rest
        // otherwise.
        read_exactly(&mut file, &mut start)?;
        if start[..4] != *MAGIC {
            return Err(BlobError::Damaged);
        }
        match u16::from_le_bytes([start[4], start[5]]) {
            VERSION => {}
            0 => return Err(BlobError::Damaged),
            _ => return Err(BlobError::Newer),
        }
        let mut stated = [0; PREFIX_BYTES - 6];
        read_exactly(&mut file, &mut stated)?;
        let lengths = Lengths::read(&stated, length).ok_or(BlobError::Damaged)?;
        Ok(BlobFile { file, lengths })
    }

    /// The fields of the item `id`, as its header holds them.
    pub(super) fn header(&mut self, id: u64, sealer: &dyn Sealer) -> Result<Vec<u8>, BlobError> {
        Ok(self.sealed_header(id, sealer)?.1)
    }

    /// The thumbnail of the item `id`, if it was given one. One the file
    /// lacks, or has without the header saying so, is damaged.
    pub(super) fn thumbnail(&mut self, id: u64, sealer: &dyn Sealer) -> Result<Option<Vec<u8>>, BlobError> {
        let (stated, _) = self.sealed_header(id, sealer)?;
        match self.lengths.thumbnail {
            length if u64::from(stated) != length => Err(BlobError::Damaged),
            0 => Ok(None),
            _ => self.part(id, Part::Thumbnail, sealer).map(Some),
        }
    }

    pub(super) fn content(&mut self, id: u64, sealer: &dyn Sealer) -> Result<Vec<u8>, BlobError> {
        self.part(id, Part::Content, sealer)
    }

    /// The thumbnail's length and the item's fields.
    fn sealed_header(&mut self, id: u64, sealer: &dyn Sealer) -> Result<(u32, Vec<u8>), BlobError> {
        let mut header = self.part(id, Part::Header, sealer)?;
        // It opened, so another build laid it out otherwise.
        let stated = header.first_chunk::<4>().map(|bytes| u32::from_le_bytes(*bytes)).ok_or(BlobError::Newer)?;
        header.drain(..4);
        Ok((stated, header))
    }

    fn part(&mut self, id: u64, part: Part, sealer: &dyn Sealer) -> Result<Vec<u8>, BlobError> {
        // `Lengths::read` checked that these sums do not pass the file's end.
        let Lengths { header, thumbnail, content } = self.lengths;
        let start = PREFIX_BYTES as u64;
        let (offset, length) = match part {
            Part::Header => (start, header),
            Part::Thumbnail => (start + header, thumbnail),
            Part::Content => (start + header + thumbnail, content),
        };
        let length = usize::try_from(length).map_err(|_| BlobError::Damaged)?;
        let mut sealed = Vec::new();
        sealed
            .try_reserve_exact(length)
            .map_err(|_| BlobError::Unreadable(io::Error::from(io::ErrorKind::OutOfMemory)))?;
        sealed.resize(length, 0);
        self.file.seek(SeekFrom::Start(offset)).map_err(BlobError::Unreadable)?;
        read_exactly(&mut self.file, &mut sealed)?;
        Ok(sealer.open(&sealed, &context(id, part))?)
    }
}

/// Fill `bytes` from `file`; one that ends first is damaged.
fn read_exactly(file: &mut File, bytes: &mut [u8]) -> Result<(), BlobError> {
    file.read_exact(bytes).map_err(|error| match error.kind() {
        io::ErrorKind::UnexpectedEof => BlobError::Damaged,
        _ => BlobError::Unreadable(error),
    })
}
