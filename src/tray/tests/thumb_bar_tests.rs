//! The thumbnail toolbar: buttons and image lists built byte for byte in the
//! layout shell32 writes, hostile ones refused without a read past their
//! end, and the toolbars the tray keeps per window.

use crate::tray::{ImageStrip, ProcessStamp, Refusal, ThumbBars, decode_buttons, decode_image_list};

const APP: ProcessStamp = ProcessStamp { id: 10, started: 1 };
const OTHER: ProcessStamp = ProcessStamp { id: 20, started: 2 };

/// Windows below 0x1000 belong to `APP`, the rest to `OTHER`.
fn owner(window: isize) -> Option<ProcessStamp> {
    match window {
        0 => None,
        1..0x1000 => Some(APP),
        _ => Some(OTHER),
    }
}

/// One 540-byte record.
fn record(mask: u32, id: u32, image: u32, icon: u32, tip: &str, flags: u32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(540);
    for word in [mask, id, image, icon] {
        bytes.extend(word.to_le_bytes());
    }
    let mut units: Vec<u16> = tip.encode_utf16().collect();
    units.resize(260, 0);
    bytes.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
    bytes.extend(flags.to_le_bytes());
    bytes
}

fn buttons(records: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = (records.len() as u32).to_le_bytes().to_vec();
    records.iter().for_each(|record| bytes.extend(record));
    bytes
}

/// An image list of `count` images `side` square, `columns` to a row, each
/// pixel `pixel(index)`, its bitmap bottom-up.
fn image_list(count: u16, side: u16, columns: u32, pixel: impl Fn(u16) -> [u8; 4]) -> Vec<u8> {
    image_list_rows(count, side, columns, false, pixel)
}

/// As `image_list`, its bitmap top-down when `top_down`.
fn image_list_rows(count: u16, side: u16, columns: u32, top_down: bool, pixel: impl Fn(u16) -> [u8; 4]) -> Vec<u8> {
    let rows = u32::from(count).div_ceil(columns).max(1);
    let (width, height) = (columns * u32::from(side), rows * u32::from(side));
    let mut stream = b"IL".to_vec();
    for half in [0x0101u16, count, count, 4, side, side] {
        stream.extend(half.to_le_bytes());
    }
    stream.extend([0xFF; 4]);
    stream.extend(0x21u16.to_le_bytes());
    stream.extend([0xFF; 8]);
    let pixels = (width * height * 4) as usize;
    stream.extend(b"BM");
    stream.extend((54 + pixels as u32).to_le_bytes());
    stream.extend([0; 4]);
    stream.extend(54u32.to_le_bytes());
    stream.extend(40u32.to_le_bytes());
    stream.extend((width as i32).to_le_bytes());
    stream.extend((if top_down { -(height as i32) } else { height as i32 }).to_le_bytes());
    stream.extend(1u16.to_le_bytes());
    stream.extend(32u16.to_le_bytes());
    stream.extend([0; 24]);
    let rows: Vec<u32> = if top_down { (0..height).collect() } else { (0..height).rev().collect() };
    for row in rows {
        for x in 0..width {
            let index = (row / u32::from(side)) * columns + x / u32::from(side);
            stream.extend(pixel(index as u16));
        }
    }
    stream.extend([0xAA; 32]);
    let mut data = (stream.len() as u32).to_le_bytes().to_vec();
    data.extend(stream);
    data
}

#[test]
fn buttons_decode_in_shell32_s_packed_layout() {
    let data = buttons(&[record(0xF, 1, 0, 0x0802E1, "Previous", 0), record(0x6, 2, 0, 0, "Play", 1)]);
    let calls = decode_buttons(&data).expect("decoded");
    assert_eq!(calls.len(), 2);
    assert_eq!((calls[0].mask, calls[0].id, calls[0].icon, calls[0].flags), (0xF, 1, 0x0802E1, 0));
    assert_eq!(calls[0].tip.as_ref().map(|tip| tip.as_str()), Some("Previous"));
    assert_eq!((calls[1].id, calls[1].flags), (2, 1));
    let tipless = decode_buttons(&buttons(&[record(0x1, 3, 2, 0, "ignored", 0)])).expect("decoded");
    assert_eq!(tipless[0].tip, None, "a tip the mask does not give is not read");
}

#[test]
fn seven_buttons_are_taken_as_windows_allows() {
    let seven: Vec<Vec<u8>> = (1..=7).map(|id| record(0x4, id, 0, 0, "tip", 0)).collect();
    let calls = decode_buttons(&buttons(&seven)).expect("seven");
    assert_eq!(calls.iter().map(|call| call.id).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6, 7]);
    let mut bars: ThumbBars<u32> = ThumbBars::default();
    bars.add(0x100, &calls, &owner, &mut copy).expect("added");
    assert_eq!(bars.bars()[0].buttons.len(), 7);
}

#[test]
fn hostile_buttons_are_refused_without_a_read_past_their_end() {
    let one = record(0x4, 1, 0, 0, "tip", 0);
    assert_eq!(decode_buttons(&buttons(&[])), Err(Refusal::Section), "no button");
    assert_eq!(decode_buttons(&buttons(&vec![one.clone(); 8])), Err(Refusal::Section), "past seven");
    let mut short = buttons(&[one.clone(), one.clone()]);
    short.truncate(short.len() - 1);
    assert_eq!(decode_buttons(&short), Err(Refusal::Section), "a record cut short");
    let mut lying = buttons(std::slice::from_ref(&one));
    lying[..4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(decode_buttons(&lying), Err(Refusal::Section), "a count the bytes do not hold");
    let unended = record(0x4, 1, 0, 0, &"x".repeat(260), 0);
    assert_eq!(decode_buttons(&buttons(&[unended])), Err(Refusal::Section), "a tip with no NUL");
    assert_eq!(decode_buttons(&[1, 0]), Err(Refusal::Section));
    for length in 0..600 {
        let _ = decode_buttons(&buttons(std::slice::from_ref(&one))[..length.min(544)]);
    }
}

#[test]
fn an_image_list_gives_each_image_from_its_place_in_the_strip_premultiplied() {
    let data = image_list(6, 16, 4, |index| [index as u8 * 10, 0, 0, 255]);
    let strip = decode_image_list(&data).expect("decoded");
    assert_eq!((strip.width, strip.height, strip.images.len()), (16, 16, 6));
    for (index, image) in strip.images.iter().enumerate() {
        assert_eq!(image.len(), 16 * 16 * 4);
        assert_eq!(&image[..4], &[index as u8 * 10, 0, 0, 255], "image {index} from row {} column {}", index / 4, index % 4);
    }
    let straight = decode_image_list(&image_list(1, 16, 4, |_| [200, 100, 50, 128])).expect("decoded");
    assert_eq!(&straight.images[0][..4], &[100, 50, 25, 128], "straight alpha premultiplied");
    let flat = decode_image_list(&image_list(1, 16, 4, |_| [9, 8, 7, 0])).expect("decoded");
    assert_eq!(&flat.images[0][..4], &[9, 8, 7, 255], "no alpha at all: opaque");
}

#[test]
fn a_top_down_strip_gives_each_image_from_its_own_row() {
    let strip = decode_image_list(&image_list_rows(6, 16, 4, true, |index| [index as u8 * 10, 0, 0, 255])).expect("decoded");
    for (index, image) in strip.images.iter().enumerate() {
        assert_eq!(&image[..4], &[index as u8 * 10, 0, 0, 255], "image {index}");
        assert_eq!(&image[image.len() - 4..], &[index as u8 * 10, 0, 0, 255], "image {index}, its last pixel");
    }
}

#[test]
fn an_image_of_no_width_or_height_and_a_compressed_strip_are_refused() {
    let good = image_list(2, 16, 4, |_| [1, 2, 3, 255]);
    for offset in [14, 16] {
        let mut empty = good.clone();
        empty[offset..offset + 2].copy_from_slice(&0u16.to_le_bytes());
        assert_eq!(decode_image_list(&empty), Err(Refusal::Section), "a side of 0 at {offset}");
    }
    let mut fields = good.clone();
    fields[4 + 28 + 14 + 16..4 + 28 + 14 + 20].copy_from_slice(&3u32.to_le_bytes());
    assert_eq!(decode_image_list(&fields), Err(Refusal::Section), "bit fields");
}

#[test]
fn hostile_image_lists_are_refused_without_a_read_past_their_end() {
    let good = image_list(2, 16, 4, |_| [1, 2, 3, 255]);
    assert!(decode_image_list(&good).is_ok());
    let mut magic = good.clone();
    magic[4] = b'X';
    assert_eq!(decode_image_list(&magic), Err(Refusal::Section));
    let mut version = good.clone();
    version[6] = 0x02;
    assert_eq!(decode_image_list(&version), Err(Refusal::Section));
    let mut huge = good.clone();
    huge[14..16].copy_from_slice(&1000u16.to_le_bytes());
    assert_eq!(decode_image_list(&huge), Err(Refusal::Section), "an image past 256");
    let mut deep = good.clone();
    deep[4 + 28 + 14 + 14..4 + 28 + 14 + 16].copy_from_slice(&24u16.to_le_bytes());
    assert_eq!(decode_image_list(&deep), Err(Refusal::Section), "not 32 bits a pixel");
    let mut many = good.clone();
    many[8..10].copy_from_slice(&9u16.to_le_bytes());
    assert_eq!(decode_image_list(&many), Err(Refusal::Section), "more images than the strip holds");
    let mut length = good.clone();
    length[..4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(decode_image_list(&length), Err(Refusal::Section));
    // The mask after the bitmap's pixels is never read.
    for cut in 0..good.len() - 32 {
        let mut short = good[..cut].to_vec();
        if cut >= 4 {
            short[..4].copy_from_slice(&((cut - 4) as u32).to_le_bytes());
        }
        assert!(decode_image_list(&short).is_err(), "{cut}");
    }
}

fn copy(icon: u32) -> Option<u32> {
    (icon != 0xDEAD).then_some(icon)
}

#[test]
fn an_add_sets_the_buttons_whole_and_an_update_changes_only_what_its_mask_gives() {
    let mut bars: ThumbBars<u32> = ThumbBars::default();
    let added = decode_buttons(&buttons(&[record(0xE, 1, 0, 0x10, "Previous", 0), record(0x5, 2, 3, 0, "Play", 0)])).expect("decoded");
    bars.add(0x100, &added, &owner, &mut copy).expect("added");
    assert!(bars.take_changed());
    let bar = &bars.bars()[0];
    assert_eq!((bar.buttons[0].icon, bar.buttons[1].image), (Some(0x10), Some(3)));
    let first = bar.sequence;
    let update = decode_buttons(&buttons(&[record(0x8, 2, 0, 0, "", 1)])).expect("decoded");
    bars.update(0x100, &update, &owner, &mut copy).expect("updated");
    let bar = &bars.bars()[0];
    assert_eq!((bar.buttons[1].flags, bar.buttons[1].image), (1, Some(3)), "the flags alone change");
    assert_eq!(bar.buttons[1].tip.as_ref().map(|tip| tip.as_str()), Some("Play"));
    assert!(bar.sequence > first, "a new set has a new number");
    let unknown = decode_buttons(&buttons(&[record(0x8, 9, 0, 0, "", 1)])).expect("decoded");
    assert_eq!(bars.update(0x100, &unknown, &owner, &mut copy), Err(Refusal::Unknown));
    assert_eq!(bars.update(0x200, &update, &owner, &mut copy), Err(Refusal::Unknown), "no toolbar yet");
    let unread = decode_buttons(&buttons(&[record(0x2, 1, 0, 0xDEAD, "", 0)])).expect("decoded");
    bars.update(0x100, &unread, &owner, &mut copy).expect("updated");
    assert_eq!(bars.bars()[0].buttons[0].icon, None, "an icon that cannot be copied shows none");
}

#[test]
fn an_image_list_may_come_first_and_toolbars_go_with_their_window_or_the_role() {
    let mut bars: ThumbBars<u32> = ThumbBars::default();
    let strip = ImageStrip { width: 16, height: 16, images: Vec::new() };
    bars.set_images(0x100, strip.clone(), &owner).expect("kept");
    assert!(bars.bars()[0].buttons.is_empty() && bars.bars()[0].strip.is_some());
    assert_eq!(bars.set_images(0, strip.clone(), &owner), Err(Refusal::BadgeWindow), "no window");
    bars.set_images(0x2000, strip.clone(), &owner).expect("kept");
    assert_eq!(bars.windows(), [0x100, 0x2000]);
    let gone = |window: isize| (window != 0x2000).then_some(APP).filter(|_| window != 0);
    bars.take_changed();
    bars.prune(&gone);
    assert_eq!(bars.windows(), [0x100]);
    assert!(bars.take_changed());
    let reused = |_: isize| Some(OTHER);
    bars.set_images(0x100, strip.clone(), &reused).expect("kept");
    assert_eq!(bars.bars()[0].process, OTHER, "a new process behind the same bits starts over");
    bars.clear();
    assert!(bars.bars().is_empty() && bars.take_changed());
    for window in 1..=crate::tray::MOST_THUMB_BARS as isize {
        bars.set_images(window, strip.clone(), &owner).expect("room");
    }
    assert_eq!(bars.set_images(0x999, strip, &owner), Err(Refusal::Flood));
}
