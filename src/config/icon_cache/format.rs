//! The pack's byte layout, little-endian throughout. A 20-byte header (magic,
//! format version, OS build, theme bit, entry count), then each entry as a
//! 72-byte head followed by its pixels. A head is key, source hash, kind,
//! pixel box, stamp (two u64), width, height, content hash, last-used day,
//! last full check day, byte length, then an FNV-1a 32 checksum of the 68
//! bytes before it. Decoding never trusts a field: every read is
//! bounds-checked, the checksum must match, and an entry's size must fit its
//! pixel box.

/// The first four bytes of every pack.
pub(super) const MAGIC: [u8; 4] = *b"HXIC";
/// The layout this build reads and writes. Any other version is discarded.
pub(super) const FORMAT_VERSION: u32 = 2;
pub(super) const HEADER_BYTES: u64 = 20;
pub(super) const HEAD_BYTES: u64 = 72;
/// The head bytes the checksum covers: all but the checksum itself.
const CHECKED_HEAD_BYTES: usize = HEAD_BYTES as usize - 4;
/// Where the entry count sits in the header, rewritten once a save knows it.
pub(super) const COUNT_OFFSET: u64 = 16;
/// The largest pixel box a pack holds; anything above is damage.
pub(super) const LARGEST_PIXELS: u32 = 1024;

// #########
// # Types #
// #########

/// What a cached icon is of. Only these kinds are kept: a window's own icon
/// names a handle, and pictures are decoded from files of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CachedKind {
    /// An installed app, by its AppsFolder parsing name.
    App,
    /// A file, folder or program.
    Path,
    /// A jump list item's icon location.
    JumpLocation,
}

impl CachedKind {
    fn code(self) -> u32 {
        match self {
            CachedKind::App => 1,
            CachedKind::Path => 2,
            CachedKind::JumpLocation => 3,
        }
    }

    fn from_code(code: u32) -> Option<CachedKind> {
        match code {
            1 => Some(CachedKind::App),
            2 => Some(CachedKind::Path),
            3 => Some(CachedKind::JumpLocation),
            _ => None,
        }
    }
}

/// What the icons in a pack were drawn under. A change between runs means
/// every entry may have been drawn differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackEnvironment {
    pub os_build: u32,
    pub light_theme: bool,
}

/// What the index knows of one entry, its pixels aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IconFacts {
    /// A second hash of the source, independent of the key, so two sources
    /// whose keys collide are told apart.
    pub source_hash: u64,
    pub kind: CachedKind,
    /// The pixel box the icon was asked for; the picture fits inside it.
    pub pixels: u32,
    /// What the source looked like when the icon was read, in the caller's
    /// terms: a size and a write time, or a package hash.
    pub stamp: [u64; 2],
    pub width: u32,
    pub height: u32,
    /// FNV-1a 64 over the pixel bytes.
    pub content_hash: u64,
    /// Days since 1970-01-01 when the icon was last drawn.
    pub last_used_day: u32,
    /// Days since 1970-01-01 when the icon was last read again from its
    /// source whatever its stamp said.
    pub full_check_day: u32,
}

impl IconFacts {
    /// The pixel byte count of a picture of this size.
    pub(super) fn byte_length(&self) -> u64 {
        u64::from(self.width).saturating_mul(u64::from(self.height)).saturating_mul(4)
    }

    /// Whether the picture fits its box and the box is not absurd.
    pub(super) fn has_sane_size(&self) -> bool {
        (1..=LARGEST_PIXELS).contains(&self.pixels)
            && (1..=self.pixels).contains(&self.width)
            && (1..=self.pixels).contains(&self.height)
    }
}

/// A pack's header as read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PackHeader {
    pub(super) environment: PackEnvironment,
    pub(super) entry_count: u32,
}

/// One entry head as read: its key, its facts when they hold together, and
/// what tells how far its pixels run, so a bad entry can be stepped over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct EntryHead {
    pub(super) key: u64,
    /// `None` when the checksum fails, the kind is unknown, the size does not
    /// fit its box or the byte length disagrees with the size.
    pub(super) facts: Option<IconFacts>,
    /// Whether the checksum matches, so the byte length can be trusted.
    pub(super) intact: bool,
    pub(super) byte_length: u64,
    /// The byte length the width and height call for.
    pub(super) size_length: u64,
}

// ############
// # Encoding #
// ############

pub(super) fn encode_header(environment: PackEnvironment, entry_count: u32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(HEADER_BYTES as usize);
    bytes.extend_from_slice(&MAGIC);
    bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    bytes.extend_from_slice(&environment.os_build.to_le_bytes());
    bytes.extend_from_slice(&u32::from(environment.light_theme).to_le_bytes());
    bytes.extend_from_slice(&entry_count.to_le_bytes());
    bytes
}

/// The header, or `None` for a wrong magic, an unknown version or a theme
/// field that is not a bit.
pub(super) fn decode_header(bytes: &[u8]) -> Option<PackHeader> {
    let mut fields = Fields { bytes };
    if fields.take::<4>()? != MAGIC || fields.u32()? != FORMAT_VERSION {
        return None;
    }
    let os_build = fields.u32()?;
    let light_theme = match fields.u32()? {
        0 => false,
        1 => true,
        _ => return None,
    };
    let entry_count = fields.u32()?;
    Some(PackHeader { environment: PackEnvironment { os_build, light_theme }, entry_count })
}

/// An entry head; the facts must be sane and the byte length must be
/// exactly what the size needs.
pub(super) fn encode_head(key: u64, facts: &IconFacts) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(HEAD_BYTES as usize);
    for part in [key, facts.source_hash] {
        bytes.extend_from_slice(&part.to_le_bytes());
    }
    for part in [facts.kind.code(), facts.pixels] {
        bytes.extend_from_slice(&part.to_le_bytes());
    }
    for part in facts.stamp {
        bytes.extend_from_slice(&part.to_le_bytes());
    }
    for part in [facts.width, facts.height] {
        bytes.extend_from_slice(&part.to_le_bytes());
    }
    bytes.extend_from_slice(&facts.content_hash.to_le_bytes());
    let byte_length = u32::try_from(facts.byte_length()).unwrap_or(u32::MAX);
    for part in [facts.last_used_day, facts.full_check_day, byte_length] {
        bytes.extend_from_slice(&part.to_le_bytes());
    }
    bytes.extend_from_slice(&head_checksum(&bytes).to_le_bytes());
    bytes
}

/// An entry head, or `None` when fewer than `HEAD_BYTES` were given.
pub(super) fn decode_head(bytes: &[u8]) -> Option<EntryHead> {
    let (checked, _) = bytes.split_at_checked(CHECKED_HEAD_BYTES)?;
    let mut fields = Fields { bytes };
    let key = fields.u64()?;
    let source_hash = fields.u64()?;
    let kind = fields.u32()?;
    let pixels = fields.u32()?;
    let stamp = [fields.u64()?, fields.u64()?];
    let width = fields.u32()?;
    let height = fields.u32()?;
    let content_hash = fields.u64()?;
    let last_used_day = fields.u32()?;
    let full_check_day = fields.u32()?;
    let byte_length = u64::from(fields.u32()?);
    let intact = fields.u32()? == head_checksum(checked);
    let size_length = u64::from(width).saturating_mul(u64::from(height)).saturating_mul(4);
    let facts = CachedKind::from_code(kind)
        .map(|kind| IconFacts {
            source_hash,
            kind,
            pixels,
            stamp,
            width,
            height,
            content_hash,
            last_used_day,
            full_check_day,
        })
        .filter(|facts| intact && facts.has_sane_size() && size_length == byte_length);
    Some(EntryHead { key, facts, intact, byte_length, size_length })
}

/// FNV-1a 32 over a head's bytes before its checksum.
pub(super) fn head_checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |hash: u32, byte| (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193))
}

/// FNV-1a 64 over the pixel bytes: what tells a damaged or changed picture
/// from the one written.
pub fn content_hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Little-endian fields read off the front of a slice; a short slice reads
/// as `None`.
struct Fields<'bytes> {
    bytes: &'bytes [u8],
}

impl Fields<'_> {
    fn take<const COUNT: usize>(&mut self) -> Option<[u8; COUNT]> {
        let (first, rest) = self.bytes.split_first_chunk::<COUNT>()?;
        self.bytes = rest;
        Some(*first)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Option<u64> {
        self.take().map(u64::from_le_bytes)
    }
}
