//! How long a shell link is, read from its own documented size fields rather
//! than trusted from anything around it: the 76-byte header, the item ID
//! list by its u16 size, the link info by its u32 size, each string the
//! flags say is there by its character count, then the extra data blocks up
//! to the terminal block. A link whose sizes run past its bytes has no
//! length.

// -- Crate Imports --
use super::bytes::{double_at, take, word_at};

/// The header's size, which is also its first field.
const HEADER_SIZE: usize = 0x4C;
/// Where the link flags sit in the header.
const FLAGS_AT: usize = 0x14;
/// `CLSID_ShellLink` as stored: the header's class, and the class a
/// `.customDestinations-ms` entry names for a link.
pub(super) const LINK_CLASS: [u8; 16] = [
    0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46,
];

const HAS_ID_LIST: u32 = 0x01;
const HAS_LINK_INFO: u32 = 0x02;
const IS_UNICODE: u32 = 0x80;
/// The string data's flags, in the order its strings follow: the name, the
/// relative path, the working folder, the arguments and the icon location.
const STRINGS: [u32; 5] = [0x04, 0x08, 0x10, 0x20, 0x40];
/// A block this small ends the extra data.
const TERMINAL_BELOW: u32 = 4;
/// The smallest block that is not the terminal: its size and its signature.
const SMALLEST_BLOCK: u32 = 8;

/// The length of the shell link at the start of `bytes`, or `None` when its
/// header is not a link's or its sizes run past `bytes`.
pub fn link_len(bytes: &[u8]) -> Option<usize> {
    let header = take(bytes, 0, HEADER_SIZE)?;
    if double_at(header, 0)? != HEADER_SIZE as u32 || take(header, 4, 16)? != LINK_CLASS {
        return None;
    }
    let flags = double_at(header, FLAGS_AT)?;
    let mut at = HEADER_SIZE;
    if flags & HAS_ID_LIST != 0 {
        at = at.checked_add(2 + usize::from(word_at(bytes, at)?))?;
    }
    if flags & HAS_LINK_INFO != 0 {
        let size = double_at(bytes, at)?;
        if size < 4 {
            return None;
        }
        at = at.checked_add(size as usize)?;
    }
    let unit = if flags & IS_UNICODE != 0 { 2 } else { 1 };
    for _ in STRINGS.iter().filter(|flag| flags & **flag != 0) {
        at = at.checked_add(2 + usize::from(word_at(bytes, at)?) * unit)?;
    }
    loop {
        let size = double_at(bytes, at)?;
        if size < TERMINAL_BELOW {
            at += 4;
            break;
        }
        if size < SMALLEST_BLOCK {
            return None;
        }
        at = at.checked_add(size as usize)?;
    }
    take(bytes, 0, at).map(<[u8]>::len)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::link_len;
    use crate::jump::fixtures::{Link, link};

    #[test]
    fn a_link_s_length_is_its_header_its_parts_and_its_terminal_block() {
        let bare = link(&Link::default());
        assert_eq!(link_len(&bare), Some(0x4C + 4), "a header and the terminal block");
        let full = Link { id_list: Some(10), link_info: Some(28), strings: vec![3, 0, 7], unicode: true, blocks: vec![12, 8] };
        let bytes = link(&full);
        let length = 0x4C + (2 + 10) + 28 + (2 + 6) + 2 + (2 + 14) + 12 + 8 + 4;
        assert_eq!(link_len(&bytes), Some(length));
        let mut followed = bytes.clone();
        followed.extend_from_slice(&[0xAB; 40]);
        assert_eq!(link_len(&followed), Some(length), "what follows is not the link's");
        let narrow = Link { strings: vec![5], unicode: false, ..Link::default() };
        assert_eq!(link_len(&link(&narrow)), Some(0x4C + 2 + 5 + 4), "one byte a character");
    }

    #[test]
    fn a_link_whose_sizes_overrun_its_bytes_has_no_length() {
        let bytes = link(&Link { id_list: Some(10), link_info: Some(28), strings: vec![3], unicode: true, blocks: vec![12] });
        for cut in 0..bytes.len() {
            assert_eq!(link_len(&bytes[..cut]), None, "cut at {cut}");
        }
        let mut huge_list = link(&Link::default());
        huge_list[0x14] |= 0x01;
        huge_list.splice(0x4C..0x4C, [0xFF, 0xFF]);
        assert_eq!(link_len(&huge_list), None, "an ID list of 65535 bytes in a short file");
        let mut small_info = link(&Link { link_info: Some(28), ..Link::default() });
        small_info[0x4C..0x50].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(link_len(&small_info), None, "link info shorter than its own size field");
        let mut huge_block = link(&Link { blocks: vec![12], ..Link::default() });
        huge_block[0x4C..0x50].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(link_len(&huge_block), None, "an extra data block past the end");
        let mut odd_block = link(&Link { blocks: vec![12], ..Link::default() });
        odd_block[0x4C..0x50].copy_from_slice(&6u32.to_le_bytes());
        assert_eq!(link_len(&odd_block), None, "a block too small for its signature");
    }

    #[test]
    fn a_link_info_or_block_too_small_for_its_own_fields_is_refused_where_it_would_otherwise_read() {
        // Each would read as a whole link were its size taken as it says:
        // link info of size 0 leaves the terminal block next, as does a
        // 4-byte block.
        let mut empty_info = link(&Link::default());
        empty_info[0x14] |= 0x02;
        empty_info.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(link_len(&empty_info), None, "link info smaller than its size field");
        let mut short_block = link(&Link::default());
        short_block.splice(0x4C..0x4C, 4u32.to_le_bytes());
        assert_eq!(link_len(&short_block), None, "a block with no room for its signature");
    }

    #[test]
    fn bytes_that_are_not_a_link_have_no_length() {
        let mut header = link(&Link::default());
        header[0] = 0x4D;
        assert_eq!(link_len(&header), None, "a header of another size");
        let mut class = link(&Link::default());
        class[4] = 0x02;
        assert_eq!(link_len(&class), None, "another class");
        assert_eq!(link_len(&[]), None);
    }
}
