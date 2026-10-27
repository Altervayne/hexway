//! Hand-built shell links and `.customDestinations-ms` files for the tests:
//! every part sized as the format says, so a test changes one field and sees
//! what the reader makes of it.

// -- Crate Imports --
use super::link_walk::LINK_CLASS;

/// The parts of a link: the ID list's and link info's sizes, each string's
/// character count in flag order, whether strings are UTF-16, and each extra
/// data block's size.
#[derive(Clone, Debug, Default)]
pub(super) struct Link {
    pub(super) id_list: Option<usize>,
    pub(super) link_info: Option<u32>,
    pub(super) strings: Vec<usize>,
    pub(super) unicode: bool,
    pub(super) blocks: Vec<u32>,
}

/// A link's bytes, as `parts` describe them.
pub(super) fn link(parts: &Link) -> Vec<u8> {
    let mut flags = 0u32;
    if parts.id_list.is_some() {
        flags |= 0x01;
    }
    if parts.link_info.is_some() {
        flags |= 0x02;
    }
    for index in 0..parts.strings.len() {
        flags |= 0x04 << index;
    }
    if parts.unicode {
        flags |= 0x80;
    }
    let mut bytes = vec![0u8; 0x4C];
    bytes[0..4].copy_from_slice(&0x4Cu32.to_le_bytes());
    bytes[4..20].copy_from_slice(&LINK_CLASS);
    bytes[0x14..0x18].copy_from_slice(&flags.to_le_bytes());
    if let Some(size) = parts.id_list {
        bytes.extend_from_slice(&(size as u16).to_le_bytes());
        bytes.extend(std::iter::repeat_n(0x11, size));
    }
    if let Some(size) = parts.link_info {
        bytes.extend_from_slice(&size.to_le_bytes());
        bytes.extend(std::iter::repeat_n(0x22, size as usize - 4));
    }
    let unit = if parts.unicode { 2 } else { 1 };
    for count in &parts.strings {
        bytes.extend_from_slice(&(*count as u16).to_le_bytes());
        bytes.extend(std::iter::repeat_n(0x41, count * unit));
    }
    for size in &parts.blocks {
        bytes.extend_from_slice(&size.to_le_bytes());
        bytes.extend(std::iter::repeat_n(0x33, *size as usize - 4));
    }
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes
}

/// One category of a file: its type's own fields, then its entries.
pub(super) enum Part {
    Named(&'static str, Vec<Vec<u8>>),
    Known(u32),
    Tasks(Vec<Vec<u8>>),
}

/// The category footer's signature.
pub(super) const FOOTER: [u8; 4] = 0xBABF_FBABu32.to_le_bytes();

/// A `.customDestinations-ms` file of `parts`, its header counting `count`
/// categories.
pub(super) fn file(count: u32, parts: &[Part]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&count.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    for part in parts {
        let links = match part {
            Part::Named(name, links) => {
                bytes.extend_from_slice(&0u32.to_le_bytes());
                let units: Vec<u16> = name.encode_utf16().collect();
                bytes.extend_from_slice(&(units.len() as u16).to_le_bytes());
                units.iter().for_each(|unit| bytes.extend_from_slice(&unit.to_le_bytes()));
                Some(links)
            }
            Part::Known(id) => {
                bytes.extend_from_slice(&1u32.to_le_bytes());
                bytes.extend_from_slice(&id.to_le_bytes());
                None
            }
            Part::Tasks(links) => {
                bytes.extend_from_slice(&2u32.to_le_bytes());
                Some(links)
            }
        };
        if let Some(links) = links {
            bytes.extend_from_slice(&(links.len() as u32).to_le_bytes());
            for link in links {
                bytes.extend_from_slice(&LINK_CLASS);
                bytes.extend_from_slice(link);
            }
        }
        bytes.extend_from_slice(&FOOTER);
    }
    bytes
}
