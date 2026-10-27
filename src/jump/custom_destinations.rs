//! The framing of an app's `.customDestinations-ms` file, read by hand since
//! Windows offers no reader: a header (version 2, the category count, a
//! reserved field), then each category - one of the app's own by name, one
//! of Windows' lists placed where the app put it, or its tasks - each closed
//! by the `0xBABFFBAB` footer. An entry is a class ID then the object's
//! stream; only shell links are walked, each to its exact end by its own
//! size fields. The file is refused whole when it is over 1 MiB, or its
//! version or last footer is not the format's; past that, the first thing
//! out of place ends the read, and the categories read whole before it are
//! kept. At most 32 categories and 64 links each are kept, and a name is at
//! most 260 UTF-16 units.

// -- Std Imports --
use std::ops::Range;

// -- Crate Imports --
use super::bytes::{double_at, take, word_at};
use super::link_walk::{LINK_CLASS, link_len};

/// The largest file read.
pub const MOST_BYTES: u64 = 1 << 20;
/// The most categories, and links in each, kept.
const MOST_CATEGORIES: usize = 32;
const MOST_LINKS: usize = 64;
/// The longest category name, in UTF-16 units.
const LONGEST_NAME: usize = 260;

const VERSION: u32 = 2;
const FOOTER: u32 = 0xBABF_FBAB;
/// The header: the version, the category count and a reserved field.
const HEADER: usize = 12;

/// One of Windows' own lists, as the app placed it among its categories.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnownList {
    Frequent,
    Recent,
}

/// One category as the file frames it: each link as its byte range in the
/// file, a name as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Category {
    Named { name: String, links: Vec<Range<usize>> },
    Known(KnownList),
    Tasks { links: Vec<Range<usize>> },
}

/// Why a whole file is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    TooLarge,
    TooShort,
    Version(u32),
    Footer,
}

/// The categories of the file `bytes`, in the app's order, or why it is
/// refused.
pub fn parse(bytes: &[u8]) -> Result<Vec<Category>, Refusal> {
    if bytes.len() as u64 > MOST_BYTES {
        return Err(Refusal::TooLarge);
    }
    if bytes.len() < HEADER + 4 {
        return Err(Refusal::TooShort);
    }
    let version = double_at(bytes, 0).ok_or(Refusal::TooShort)?;
    if version != VERSION {
        return Err(Refusal::Version(version));
    }
    if double_at(bytes, bytes.len() - 4) != Some(FOOTER) {
        return Err(Refusal::Footer);
    }
    let count = double_at(bytes, 4).ok_or(Refusal::TooShort)? as usize;
    let mut categories = Vec::new();
    let mut at = HEADER;
    for _ in 0..count.min(MOST_CATEGORIES) {
        let Some((category, next)) = category_at(bytes, at) else {
            break;
        };
        categories.push(category);
        at = next;
    }
    Ok(categories)
}

/// The category at `at` and where the next begins, when it is whole.
fn category_at(bytes: &[u8], at: usize) -> Option<(Category, usize)> {
    let kind = double_at(bytes, at)?;
    let mut at = at + 4;
    let category = match kind {
        0 => {
            let units = usize::from(word_at(bytes, at)?);
            if units > LONGEST_NAME {
                return None;
            }
            let name = take(bytes, at + 2, units * 2)?;
            let name: Vec<u16> = name.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
            let (links, next) = links_at(bytes, at + 2 + units * 2)?;
            at = next;
            Category::Named { name: String::from_utf16_lossy(&name), links }
        }
        1 => {
            let list = match double_at(bytes, at)? {
                1 => KnownList::Frequent,
                2 => KnownList::Recent,
                _ => return None,
            };
            at += 4;
            Category::Known(list)
        }
        2 => {
            let (links, next) = links_at(bytes, at)?;
            at = next;
            Category::Tasks { links }
        }
        _ => return None,
    };
    (double_at(bytes, at)? == FOOTER).then_some((category, at + 4))
}

/// The links counted at `at`, the first 64 kept, and where they end. Every
/// counted entry is walked, so a count larger than the file holds ends the
/// read at the file's end.
fn links_at(bytes: &[u8], at: usize) -> Option<(Vec<Range<usize>>, usize)> {
    let count = double_at(bytes, at)?;
    let mut at = at + 4;
    let mut links = Vec::new();
    for _ in 0..count {
        if take(bytes, at, LINK_CLASS.len())? != LINK_CLASS {
            return None;
        }
        at += LINK_CLASS.len();
        let length = link_len(bytes.get(at..)?)?;
        if links.len() < MOST_LINKS {
            links.push(at..at + length);
        }
        at += length;
    }
    Some((links, at))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Category, KnownList, MOST_BYTES, Refusal, parse};
    use crate::jump::fixtures::{FOOTER, Link, Part, file, link};

    fn task() -> Vec<u8> {
        link(&Link { id_list: Some(20), strings: vec![4], unicode: true, ..Link::default() })
    }

    fn links_of(category: &Category) -> usize {
        match category {
            Category::Named { links, .. } | Category::Tasks { links } => links.len(),
            Category::Known(_) => 0,
        }
    }

    fn count(bytes: &[u8]) -> Result<usize, Refusal> {
        parse(bytes).map(|categories| categories.len())
    }

    #[test]
    fn a_whole_file_reads_each_category_in_the_app_s_order() {
        let parts = [Part::Named("Most visited", vec![task(), task()]), Part::Known(2), Part::Tasks(vec![task()])];
        let bytes = file(3, &parts);
        let categories = parse(&bytes).expect("a valid file");
        assert_eq!(categories.len(), 3);
        assert!(matches!(&categories[0], Category::Named { name, links } if name == "Most visited" && links.len() == 2));
        assert_eq!(categories[1], Category::Known(KnownList::Recent));
        let Category::Tasks { links } = &categories[2] else {
            panic!("the tasks come last");
        };
        assert_eq!(bytes[links[0].clone()], task()[..], "each link is its exact bytes");
        assert_eq!(parse(&file(1, &[Part::Known(1)])), Ok(vec![Category::Known(KnownList::Frequent)]));
    }

    #[test]
    fn a_file_too_large_too_short_of_another_version_or_without_its_footer_is_refused() {
        let mut large = file(1, &[Part::Known(2)]);
        large.splice(12..12, std::iter::repeat_n(0, MOST_BYTES as usize));
        assert_eq!(parse(&large), Err(Refusal::TooLarge));
        assert_eq!(parse(&[2, 0, 0, 0]), Err(Refusal::TooShort));
        let mut version = file(1, &[Part::Known(2)]);
        version[0] = 3;
        assert_eq!(parse(&version), Err(Refusal::Version(3)));
        let mut footer = file(1, &[Part::Known(2)]);
        let last = footer.len() - 1;
        footer[last] = 0;
        assert_eq!(parse(&footer), Err(Refusal::Footer));
    }

    #[test]
    fn a_read_cut_short_keeps_the_categories_whole_before_it() {
        let whole = file(2, &[Part::Tasks(vec![task()]), Part::Tasks(vec![task(), task()])]);
        let first_end = 12 + 4 + 4 + 16 + task().len() + 4;
        for cut in first_end..whole.len() - 4 {
            let mut truncated = whole[..cut].to_vec();
            truncated.extend_from_slice(&FOOTER);
            assert_eq!(count(&truncated), Ok(1), "cut at {cut}");
        }
        let mut wrong_class = whole.clone();
        wrong_class[first_end + 4 + 4] ^= 0xFF;
        assert_eq!(count(&wrong_class), Ok(1), "a class that is not a link's");
        let mut unknown_type = whole.clone();
        unknown_type[first_end] = 7;
        assert_eq!(count(&unknown_type), Ok(1), "a type the format has not");
    }

    #[test]
    fn hostile_counts_and_lengths_end_the_read_inside_the_file() {
        let mut categories = file(1, &[Part::Known(2)]);
        categories[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(count(&categories), Ok(1), "far more categories counted than there are");
        let many: Vec<Part> = (0..40).map(|_| Part::Known(1)).collect();
        assert_eq!(count(&file(40, &many)), Ok(32), "at most 32 kept");
        let mut links = file(1, &[Part::Tasks(vec![task()])]);
        links[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(parse(&links), Ok(Vec::new()), "far more links counted than there are");
        let plenty = file(1, &[Part::Tasks((0..70).map(|_| task()).collect())]);
        assert_eq!(parse(&plenty).map(|read| links_of(&read[0])), Ok(64), "at most 64 kept, the rest walked");
        let mut name = file(1, &[Part::Named("x", vec![task()])]);
        name[16..18].copy_from_slice(&261u16.to_le_bytes());
        assert_eq!(parse(&name), Ok(Vec::new()), "a name over 260 units");
        let mut huge_name = file(1, &[Part::Named("x", vec![task()])]);
        huge_name[16..18].copy_from_slice(&u16::MAX.to_le_bytes());
        assert_eq!(parse(&huge_name), Ok(Vec::new()));
        let mut known = file(1, &[Part::Known(2)]);
        known[16..20].copy_from_slice(&9u32.to_le_bytes());
        assert_eq!(parse(&known), Ok(Vec::new()), "a list Windows has not");
    }

    #[test]
    fn a_link_whose_sizes_overrun_ends_the_read() {
        let mut overrun = task();
        overrun[0x4C..0x4E].copy_from_slice(&u16::MAX.to_le_bytes());
        let bytes = file(2, &[Part::Known(2), Part::Tasks(vec![overrun])]);
        assert_eq!(parse(&bytes), Ok(vec![Category::Known(KnownList::Recent)]));
    }
}
