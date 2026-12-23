//! The bytes of an item's file: each part alone and in its place only, every
//! cut, lengths that lie, and a newer version.

use super::blob_codec::{BlobFile, Lengths, PlainParts, encode as encode_blob};
use super::outcome::{BlobError, StoreError};
use super::test_store::sealer;
use crate::config::scratch::ScratchDirectory;

const ID: u64 = 0x0123_4567_89ab_cdef;

fn blob(thumbnail: Option<&[u8]>) -> Vec<u8> {
    encode_blob(ID, &PlainParts { header: b"header", thumbnail, content: b"content" }, &sealer()).unwrap()
}

/// A reader of one part, for what every part shares.
type Read = fn(&mut BlobFile, u64) -> Result<Vec<u8>, BlobError>;

const HEADER: Read = |file, id| file.header(id, &sealer());
const THUMBNAIL: Read = |file, id| file.thumbnail(id, &sealer()).map(Option::unwrap_or_default);
const CONTENT: Read = |file, id| file.content(id, &sealer());

fn part(scratch: &ScratchDirectory, bytes: &[u8], id: u64, read: Read) -> Result<Vec<u8>, BlobError> {
    read(&mut BlobFile::open(&scratch.write("item.hbi", bytes))?, id)
}

/// Where the header and then the thumbnail of `bytes` end.
fn ends(bytes: &[u8]) -> (usize, usize) {
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    (22 + word(6), 22 + word(6) + word(10))
}

#[test]
fn each_part_of_an_item_opens_alone_and_only_in_its_place() {
    let scratch = ScratchDirectory::new("hexboard_blob_parts");
    let bytes = blob(Some(b"thumbnail"));
    for (which, plain) in [(HEADER, &b"header"[..]), (THUMBNAIL, b"thumbnail"), (CONTENT, b"content")] {
        assert_eq!(part(&scratch, &bytes, ID, which).unwrap(), plain);
        // Another item's id is another place.
        assert!(matches!(part(&scratch, &bytes, ID + 1, which), Err(BlobError::Damaged)));
    }
    let mut bare = BlobFile::open(&scratch.write("bare.hbi", &blob(None))).unwrap();
    assert_eq!(bare.thumbnail(ID, &sealer()).unwrap(), None);

    // A damaged thumbnail leaves the rest whole.
    let mut damaged = bytes.clone();
    damaged[ends(&bytes).0] ^= 1;
    assert!(matches!(part(&scratch, &damaged, ID, THUMBNAIL), Err(BlobError::Damaged)));
    assert!(part(&scratch, &damaged, ID, HEADER).is_ok());
    assert!(part(&scratch, &damaged, ID, CONTENT).is_ok());
    assert!(matches!(BlobFile::open(&scratch.path.join("none.hbi")), Err(BlobError::Missing)));
}

#[test]
fn a_part_does_not_open_in_the_place_of_another() {
    let scratch = ScratchDirectory::new("hexboard_blob_swapped");
    let bytes = blob(Some(b"thumbnail"));
    let (header, thumbnail) = ends(&bytes);
    let sealed = [&bytes[22..header], &bytes[header..thumbnail], &bytes[thumbnail..]];
    let swapped = |order: [usize; 3]| {
        let parts = order.map(|at| sealed[at]);
        let mut file = bytes[..6].to_vec();
        file.extend((parts[0].len() as u32).to_le_bytes());
        file.extend((parts[1].len() as u32).to_le_bytes());
        file.extend((parts[2].len() as u64).to_le_bytes());
        [file, parts.concat()].concat()
    };
    assert_eq!(part(&scratch, &swapped([0, 1, 2]), ID, CONTENT).unwrap(), b"content");
    for order in [[2, 1, 0], [1, 2, 0], [1, 0, 2], [0, 0, 0], [1, 1, 1], [2, 2, 2]] {
        let file = swapped(order);
        for (place, read) in [HEADER, THUMBNAIL, CONTENT].into_iter().enumerate() {
            if order[place] != place {
                assert!(matches!(part(&scratch, &file, ID, read), Err(BlobError::Damaged)), "{order:?} {place}");
            }
        }
    }
}

#[test]
fn a_thumbnail_taken_out_or_put_in_is_noticed() {
    let scratch = ScratchDirectory::new("hexboard_blob_stripped");
    let bytes = blob(Some(b"thumbnail"));
    let (header, thumbnail) = ends(&bytes);
    let mut stripped = [&bytes[..header], &bytes[thumbnail..]].concat();
    stripped[10..14].copy_from_slice(&[0; 4]);
    assert!(matches!(part(&scratch, &stripped, ID, THUMBNAIL), Err(BlobError::Damaged)));
    assert_eq!(part(&scratch, &stripped, ID, HEADER).unwrap(), b"header");
    assert_eq!(part(&scratch, &stripped, ID, CONTENT).unwrap(), b"content");

    let bare = blob(None);
    let added = &bytes[header..thumbnail];
    let mut grown = [&bare[..ends(&bare).0], added, &bare[ends(&bare).0..]].concat();
    grown[10..14].copy_from_slice(&(added.len() as u32).to_le_bytes());
    assert!(matches!(part(&scratch, &grown, ID, THUMBNAIL), Err(BlobError::Damaged)));
}

#[test]
fn an_item_file_cut_anywhere_or_grown_is_damaged() {
    let scratch = ScratchDirectory::new("hexboard_blob_cut");
    let bytes = blob(Some(b"thumbnail"));
    for end in 0..bytes.len() {
        let read = part(&scratch, &bytes[..end], ID, HEADER);
        assert!(matches!(read, Err(BlobError::Damaged)), "cut at {end}");
    }
    let grown = [&bytes[..], b"x"].concat();
    assert!(matches!(part(&scratch, &grown, ID, HEADER), Err(BlobError::Damaged)));
}

#[test]
fn a_stated_length_is_never_believed_past_the_file() {
    let scratch = ScratchDirectory::new("hexboard_blob_lengths");
    let bytes = blob(None);
    let four_gigabytes = 4u64 * 1024 * 1024 * 1024;
    for content in [four_gigabytes, u64::MAX, u64::MAX - 21, 0] {
        let mut lying = bytes.clone();
        lying[14..22].copy_from_slice(&content.to_le_bytes());
        assert!(matches!(part(&scratch, &lying, ID, CONTENT), Err(BlobError::Damaged)), "{content}");
    }
    for at in [6, 10] {
        let mut lying = bytes.clone();
        lying[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(part(&scratch, &lying, ID, HEADER), Err(BlobError::Damaged)));
    }
}

#[test]
fn a_part_over_its_cap_is_refused_whatever_the_file_s_size() {
    const HALF_GIGABYTE: u64 = 512 * 1024 * 1024;
    let stated = |header: u32, thumbnail: u32, content: u64| {
        let bytes = [&header.to_le_bytes()[..], &thumbnail.to_le_bytes(), &content.to_le_bytes()].concat();
        let file = 22 + u64::from(header) + u64::from(thumbnail) + content;
        Lengths::read(&bytes.try_into().unwrap(), file).is_some()
    };
    assert!(stated(1024 * 1024, 16 * 1024 * 1024, HALF_GIGABYTE));
    assert!(!stated(1, 0, HALF_GIGABYTE + 1));
    assert!(!stated(1, 16 * 1024 * 1024 + 1, 1));
    assert!(!stated(1024 * 1024 + 1, 0, 1));
}

#[test]
fn an_item_file_of_a_newer_version_is_not_damage() {
    let scratch = ScratchDirectory::new("hexboard_blob_newer");
    let mut bytes = blob(None);
    bytes[4..6].copy_from_slice(&2u16.to_le_bytes());
    assert!(matches!(part(&scratch, &bytes, ID, HEADER), Err(BlobError::Newer)));
    bytes[4..6].copy_from_slice(&0u16.to_le_bytes());
    assert!(matches!(part(&scratch, &bytes, ID, HEADER), Err(BlobError::Damaged)));
}

#[test]
fn a_header_past_its_cap_is_refused_before_a_file_is_made() {
    let header = vec![0; 1024 * 1024];
    let parts = PlainParts { header: &header, thumbnail: None, content: b"" };
    assert!(matches!(encode_blob(ID, &parts, &sealer()), Err(StoreError::TooLarge)));
}
