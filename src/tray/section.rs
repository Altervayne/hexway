//! What shell32 places in a shared section for the taskbar list's calls
//! that carry more than a number: the overlay's description, and the
//! thumbnail toolbar's buttons and images. The tray maps the section inside
//! the call and hands its region's bytes here; the data starts 16 bytes in,
//! after shell32's own header. Nothing is read past the region, and a
//! string with no end inside its bound is refused, never cut.

// -- Crate Imports --
use super::admission::Refusal;
use super::text::one_line;
use crate::ui::copy::ShownText;

/// Where a section's data starts in its region.
pub(crate) const SECTION_HEADER: usize = 16;
/// The most UTF-16 units of a description kept, its NUL aside.
pub(crate) const MOST_DESCRIPTION: usize = 260;

/// The data of a section whose mapped region is `region`.
pub(crate) fn section_data(region: &[u8]) -> Result<&[u8], Refusal> {
    region.get(SECTION_HEADER..).ok_or(Refusal::Section)
}

/// The UTF-16 units of `bytes` up to the first NUL among the first `most`
/// and the next; `None` when no NUL lies within.
pub(super) fn terminated(bytes: &[u8], most: usize) -> Option<Vec<u16>> {
    let mut units = Vec::new();
    for pair in bytes.chunks_exact(2).take(most + 1) {
        let unit = u16::from_le_bytes([pair[0], pair[1]]);
        if unit == 0 {
            return Some(units);
        }
        units.push(unit);
    }
    None
}

/// The overlay description in a section whose mapped region is `region`, on
/// one line; `None` for an empty one.
pub(crate) fn description_of(region: &[u8]) -> Result<Option<ShownText>, Refusal> {
    let units = terminated(section_data(region)?, MOST_DESCRIPTION).ok_or(Refusal::Section)?;
    let text = one_line(&units);
    Ok((!text.is_empty()).then_some(text))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MOST_DESCRIPTION, SECTION_HEADER, description_of, section_data, terminated};
    use crate::tray::admission::Refusal;

    /// A region holding `text` after the header, then a NUL when `ended`,
    /// then `tail` more bytes.
    fn region(text: &str, ended: bool, tail: usize) -> Vec<u8> {
        let mut bytes = vec![0xEE; SECTION_HEADER];
        bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        if ended {
            bytes.extend([0, 0]);
        }
        bytes.extend(std::iter::repeat_n(b'x', tail));
        bytes
    }

    #[test]
    fn the_description_starts_after_the_header_and_ends_at_its_nul() {
        let read = description_of(&region("3 unread messages", true, 40)).expect("read");
        assert_eq!(read.as_ref().map(|text| text.as_str()), Some("3 unread messages"));
        assert_eq!(description_of(&region("", true, 8)), Ok(None), "an empty one clears");
        let lines = description_of(&region("two\r\nlines", true, 0)).expect("read");
        assert_eq!(lines.as_ref().map(|text| text.as_str()), Some("two lines"), "one line");
    }

    #[test]
    fn a_description_with_no_nul_inside_its_bound_or_region_is_refused() {
        assert_eq!(description_of(&region("no end", false, 0)), Err(Refusal::Section), "the region ends first");
        let longest = "a".repeat(MOST_DESCRIPTION);
        assert!(description_of(&region(&longest, true, 0)).is_ok(), "260 and its NUL");
        let over = "a".repeat(MOST_DESCRIPTION + 1);
        assert_eq!(description_of(&region(&over, true, 0)), Err(Refusal::Section), "past the cap, never cut");
        assert_eq!(description_of(&[0; SECTION_HEADER - 1]), Err(Refusal::Section), "shorter than the header");
        assert_eq!(description_of(&[0; SECTION_HEADER + 1]), Err(Refusal::Section), "half a unit");
    }

    #[test]
    fn the_data_and_a_terminated_string_never_read_past_their_bytes() {
        assert_eq!(section_data(&[1; SECTION_HEADER]), Ok(&[][..]));
        assert_eq!(section_data(&[]), Err(Refusal::Section));
        assert_eq!(terminated(&[b'a', 0, 0, 0], 4), Some(vec![u16::from(b'a')]));
        assert_eq!(terminated(&[b'a', 0, b'b', 0, 0, 0], 1), None, "the NUL lies past the bound");
        assert_eq!(terminated(&[], 4), None);
    }
}
