//! The icon file both programs carry, `assets/hexway.ico`: it holds exactly
//! the twelve sides it is meant to, in every frame each pixel that shows
//! (alpha 128 or more) is one of the logo's two colours, and every hinted
//! frame is its row filled by exact area. The small frames are 32-bit
//! bitmaps, read as they are; the 256 frame is a PNG, inflated by
//! `inflate_tests.rs` and unfiltered here, each step with a test of its own,
//! since the build takes no image crate.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::inflate_tests::inflate;
use super::logo::{BAR_COLOUR, BRACKETS_COLOUR};
use super::logo_rows::row_sides;
use super::row_raster_tests::exact_area_pixels;
use crate::render::Color;

/// The sides the icon holds, in the order it lists them.
const SIDES: [u32; 12] = [16, 20, 24, 28, 30, 32, 36, 40, 42, 48, 64, 256];

/// The entries `icon_write_tests.rs` makes from the rows: the rows exactly.
pub(super) const NEW_SIDES: [u32; 2] = [28, 42];

/// The sides the icon holds unhinted, drawn from the vector logo.
const UNHINTED_SIDES: [u32; 2] = [64, 256];

/// The PNG file signature.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// One frame: its side and its pixels as straight red, green, blue, alpha.
struct Frame {
    side: u32,
    pixels: Vec<[u8; 4]>,
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

pub(super) fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn big_u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// The icon file in the source tree.
pub(super) fn icon_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join("hexway.ico")
}

/// Every entry of the icon file `bytes`, in its order: its side, its
/// directory record and its image as stored.
pub(super) fn entries(bytes: &[u8]) -> Vec<(u32, [u8; 16], Vec<u8>)> {
    assert_eq!((u16_at(bytes, 0), u16_at(bytes, 2)), (0, 1), "an icon file");
    (0..usize::from(u16_at(bytes, 4)))
        .map(|index| {
            let entry = 6 + 16 * index;
            let side = match bytes[entry] {
                0 => 256,
                side => u32::from(side),
            };
            let (size, offset) = (u32_at(bytes, entry + 8) as usize, u32_at(bytes, entry + 12) as usize);
            let record: [u8; 16] = bytes[entry..entry + 16].try_into().expect("a directory record");
            (side, record, bytes[offset..offset + size].to_vec())
        })
        .collect()
}

/// Every frame of the icon file `bytes`.
fn frames(bytes: &[u8]) -> Vec<Frame> {
    entries(bytes)
        .into_iter()
        .map(|(side, _, image)| {
            let pixels = if image.starts_with(PNG_SIGNATURE) { png_pixels(&image, side) } else { bitmap_pixels(&image, side) };
            Frame { side, pixels }
        })
        .collect()
}

/// A 32-bit bitmap frame's pixels: rows bottom up, blue first, its height
/// counting the mask under it twice.
pub(super) fn bitmap_pixels(image: &[u8], side: u32) -> Vec<[u8; 4]> {
    let header = u32_at(image, 0) as usize;
    assert_eq!((u32_at(image, 4), u32_at(image, 8), u16_at(image, 14)), (side, side * 2, 32), "a 32-bit bitmap");
    let side = side as usize;
    let mut pixels = Vec::with_capacity(side * side);
    for row in (0..side).rev() {
        for column in 0..side {
            let at = header + 4 * (row * side + column);
            pixels.push([image[at + 2], image[at + 1], image[at], image[at + 3]]);
        }
    }
    pixels
}

/// A PNG frame's pixels: eight-bit RGBA, not interlaced, its rows unfiltered.
fn png_pixels(image: &[u8], side: u32) -> Vec<[u8; 4]> {
    let (mut at, mut compressed) = (PNG_SIGNATURE.len(), Vec::new());
    while at < image.len() {
        let (length, kind) = (big_u32_at(image, at) as usize, &image[at + 4..at + 8]);
        let data = &image[at + 8..at + 8 + length];
        match kind {
            b"IHDR" => {
                assert_eq!((big_u32_at(data, 0), big_u32_at(data, 4)), (side, side));
                assert_eq!((data[8], data[9], data[12]), (8, 6, 0), "eight-bit RGBA, not interlaced");
            }
            b"IDAT" => compressed.extend_from_slice(data),
            _ => {}
        }
        at += 12 + length;
    }
    // A zlib stream: two header bytes, then the deflate data.
    unfilter(&inflate(&compressed[2..]), side)
}

/// The pixels of `raw`, rows `side` RGBA pixels wide, each after its filter
/// byte, with every row's filter undone.
fn unfilter(raw: &[u8], side: u32) -> Vec<[u8; 4]> {
    let stride = side as usize * 4;
    let (mut previous, mut pixels) = (vec![0u8; stride], Vec::new());
    for line in raw.chunks(stride + 1) {
        let (filter, mut row) = (line[0], line[1..].to_vec());
        for index in 0..stride {
            let left = if index >= 4 { row[index - 4] } else { 0 };
            let (up, up_left) = (previous[index], if index >= 4 { previous[index - 4] } else { 0 });
            let predicted = match filter {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => paeth(left, up, up_left),
                other => panic!("filter {other}"),
            };
            row[index] = row[index].wrapping_add(predicted);
        }
        pixels.extend(row.chunks(4).map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]]));
        previous = row;
    }
    pixels
}

fn paeth(left: u8, up: u8, up_left: u8) -> u8 {
    let (a, b, c) = (i16::from(left), i16::from(up), i16::from(up_left));
    let estimate = a + b - c;
    let (to_a, to_b, to_c) = ((estimate - a).abs(), (estimate - b).abs(), (estimate - c).abs());
    if to_a <= to_b && to_a <= to_c {
        left
    } else if to_b <= to_c {
        up
    } else {
        up_left
    }
}

/// `colour` as eight-bit red, green and blue.
fn rgb(colour: Color) -> [u8; 3] {
    [colour.red, colour.green, colour.blue].map(|channel| (channel * 255.0).round() as u8)
}

#[test]
fn every_row_filter_is_undone() {
    // Two pixels a row, five rows: each row filtered its own way, from none
    // to Paeth, against the row above it as written.
    let rows: Vec<[u8; 8]> = (0..5u8).map(|row| [9, 200, 31, 255, 17 + row * 40, 3, 250, 128 + row]).collect();
    let mut raw = Vec::new();
    let mut previous = [0u8; 8];
    for (filter, row) in rows.iter().enumerate() {
        raw.push(filter as u8);
        for index in 0..8 {
            let left = if index >= 4 { row[index - 4] } else { 0 };
            let (up, up_left) = (previous[index], if index >= 4 { previous[index - 4] } else { 0 });
            let predicted = match filter {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                _ => paeth(left, up, up_left),
            };
            raw.push(row[index].wrapping_sub(predicted));
        }
        previous = *row;
    }
    let pixels = unfilter(&raw, 2);
    let written: Vec<[u8; 4]> = rows.iter().flat_map(|row| [[row[0], row[1], row[2], row[3]], [row[4], row[5], row[6], row[7]]]).collect();
    assert_eq!(pixels, written);
    assert_ne!(raw[10..18], rows[1][..], "the filtered rows differ from the pixels");
    // Paeth takes whichever neighbour is nearest left + up - up left.
    assert_eq!([paeth(20, 10, 5), paeth(10, 20, 5), paeth(10, 20, 15)], [20, 20, 15]);
}

#[test]
fn the_rows_rebuild_every_hinted_entry_and_the_new_ones_exactly() {
    let frames = frames(&std::fs::read(icon_path()).expect("the icon"));
    let hinted: Vec<u32> = SIDES.into_iter().filter(|side| !UNHINTED_SIDES.contains(side)).collect();
    let in_rows: Vec<u32> = row_sides().into_iter().filter(|side| *side <= 48).collect();
    assert_eq!(hinted, in_rows, "every hinted entry has its row, and every row up to 48 its entry");
    for frame in frames.iter().filter(|frame| hinted.contains(&frame.side)) {
        let made = exact_area_pixels(frame.side);
        let largest = frame
            .pixels
            .iter()
            .zip(&made)
            .flat_map(|(stored, made)| stored.iter().zip(made).map(|(stored, made)| stored.abs_diff(*made)))
            .max()
            .expect("pixels");
        assert!(largest <= 1, "{}: a channel differs by {largest} of 255", frame.side);
        if NEW_SIDES.contains(&frame.side) {
            assert!(frame.pixels == made, "{}: the row exactly", frame.side);
        }
    }
}

#[test]
fn the_icon_holds_exactly_its_sides_each_in_the_logo_s_two_colours() {
    let bytes = std::fs::read(icon_path()).expect("the icon");
    let frames = frames(&bytes);
    assert_eq!(frames.iter().map(|frame| frame.side).collect::<Vec<_>>(), SIDES);
    let colours = [rgb(BRACKETS_COLOUR), rgb(BAR_COLOUR)];
    assert_eq!(colours, [[0xDD, 0x6B, 0x0D], [0xAC, 0x5C, 0x1A]]);
    for frame in &frames {
        assert_eq!(frame.pixels.len(), (frame.side * frame.side) as usize);
        let shown: Vec<&[u8; 4]> = frame.pixels.iter().filter(|pixel| pixel[3] >= 128).collect();
        assert!(shown.len() > (frame.side * frame.side / 8) as usize, "{}: the logo is drawn", frame.side);
        for pixel in shown {
            assert!(colours.contains(&[pixel[0], pixel[1], pixel[2]]), "{}: {pixel:?}", frame.side);
        }
    }
}
