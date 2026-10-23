//! Writing the icon file's entries that the hinted rows make: each a 32-bit
//! bitmap in the logo's two inks, filled by exact area, as the file's other
//! small frames are stored. The writer is an ignored test, run by hand when a
//! row joins the icon; `icon_file_tests.rs` then holds the file to the rows.

// -- Crate Imports --
use super::icon_file_tests::{NEW_SIDES, bitmap_pixels, entries, icon_path, u32_at};
use super::row_raster_tests::exact_area_pixels;

/// A 32-bit bitmap image of straight RGBA `pixels`, rows first: its header,
/// the colours bottom up with blue first, then the one-bit mask, set where a
/// pixel is clear, each row padded to four bytes. Its height and its image
/// size count the mask.
fn bitmap_image(side: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    let mask_row = (side as usize).div_ceil(32) * 4;
    let image_size = side * side * 4 + mask_row as u32 * side;
    let mut image = Vec::new();
    for value in [40, side, side * 2] {
        image.extend_from_slice(&value.to_le_bytes());
    }
    image.extend_from_slice(&1u16.to_le_bytes());
    image.extend_from_slice(&32u16.to_le_bytes());
    for value in [0, image_size, 0, 0, 0, 0] {
        image.extend_from_slice(&value.to_le_bytes());
    }
    let side = side as usize;
    for row in (0..side).rev() {
        for pixel in &pixels[row * side..(row + 1) * side] {
            image.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    for row in (0..side).rev() {
        let mut bits = vec![0u8; mask_row];
        for (column, pixel) in pixels[row * side..(row + 1) * side].iter().enumerate() {
            if pixel[3] == 0 {
                bits[column / 8] |= 0x80 >> (column % 8);
            }
        }
        image.extend_from_slice(&bits);
    }
    image
}

/// An icon file of `entries`, in order, each record's size and offset set
/// to its image.
fn icon_file(entries: &[(u32, [u8; 16], Vec<u8>)]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for value in [0u16, 1, entries.len() as u16] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    let mut offset = 6 + 16 * entries.len();
    for (_, record, image) in entries {
        bytes.extend_from_slice(&record[..8]);
        bytes.extend_from_slice(&(image.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += image.len();
    }
    for (_, _, image) in entries {
        bytes.extend_from_slice(image);
    }
    bytes
}

#[test]
fn a_bitmap_image_reads_back_as_written_with_its_mask() {
    let pixels: Vec<[u8; 4]> =
        (0..9u8).map(|index| [index, 0x6B, 0x0D, if index % 4 == 0 { 0 } else { 30 * index }]).collect();
    let image = bitmap_image(3, &pixels);
    assert_eq!(image.len(), 40 + 9 * 4 + 3 * 4);
    assert_eq!(u32_at(&image, 20), 9 * 4 + 3 * 4, "its image size counts the mask");
    assert_eq!(bitmap_pixels(&image, 3), pixels);
    // The mask's rows, bottom up: pixels 8, then 4, then 0 are clear.
    assert_eq!([image[76], image[80], image[84]], [0x20, 0x40, 0x80]);
    let file = icon_file(&[(3, [3, 3, 0, 0, 1, 0, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0], image.clone())]);
    let [(side, _, read)] = &entries(&file)[..] else {
        panic!("one entry");
    };
    assert_eq!((*side, read), (3, &image));
}

/// Writes the rows' new entries into the icon file, every other entry kept
/// as stored, all in ascending order; writing again changes nothing. Run by
/// hand: `cargo test --lib -- --ignored the_rows_new_entries`.
#[test]
#[ignore = "writes assets/hexway.ico"]
fn the_rows_new_entries_are_written_into_the_icon_file() {
    let mut entries = entries(&std::fs::read(icon_path()).expect("the icon"));
    entries.retain(|(side, _, _)| !NEW_SIDES.contains(side));
    for side in NEW_SIDES {
        let record = [side as u8, side as u8, 0, 0, 1, 0, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        entries.push((side, record, bitmap_image(side, &exact_area_pixels(side))));
    }
    entries.sort_by_key(|(side, _, _)| *side);
    std::fs::write(icon_path(), icon_file(&entries)).expect("the icon is written");
}
