//! Hexway's own appbar messages while its tray holds the role: the copy is
//! laid out byte for byte as shell32 lays it out, its section handle goes
//! whole, the rectangle is read back from the shared section where the tray
//! leaves it, and a held tray sends straight to Explorer's.

use crate::tray::wire::word_at;
use crate::tray::{APPBAR_COPY_SIZE, APPBAR_DATA_SIZE, AppbarData, AppbarRoute, appbar_copy, appbar_route, rect_read_back};

fn word(bytes: &[u8], offset: usize) -> u32 {
    word_at(bytes, offset).expect("four bytes")
}

fn wide_word(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().expect("eight bytes"))
}

fn bar() -> AppbarData {
    AppbarData { window: 0x0004_0A2C, callback: 0xC0DE, edge: 3, rect: (0, 775, 1280, 823), lparam: -2 }
}

#[test]
fn the_copy_is_sixty_four_bytes_with_the_forty_byte_data_first() {
    assert_eq!((APPBAR_DATA_SIZE, APPBAR_COPY_SIZE), (40, 64));
    let copy = appbar_copy(&bar(), 3, 0xC070, 4584);
    assert_eq!(copy.len(), 64);
    assert_eq!(word(&copy, 0), 40, "the data's own size");
    assert_eq!(word(&copy, 4), 0x0004_0A2C, "the window, 32 bits");
    assert_eq!(word(&copy, 8), 0xC0DE, "the callback message");
    assert_eq!(word(&copy, 12), 3, "the edge");
    assert_eq!([word(&copy, 16), word(&copy, 20), word(&copy, 24), word(&copy, 28)], [0, 775, 1280, 823]);
    assert_eq!(wide_word(&copy, 32) as i64, -2, "lParam, 64 bits");
    assert_eq!(word(&copy, 40), 3, "the message");
    assert_eq!(word(&copy, 44), 0, "alignment");
    assert_eq!(wide_word(&copy, 48), 0xC070, "the shared section, 64 bits");
    assert_eq!(word(&copy, 56), 4584, "the process the section is valid in");
    assert_eq!(word(&copy, 60), 0, "padding");
    assert_eq!(copy[..40], bar().bytes(), "the section carries the same data");
}

#[test]
fn the_section_handle_is_never_truncated() {
    let handle = 0x0000_01EF_B384_9B00u64;
    assert!(handle > u64::from(u32::MAX));
    let copy = appbar_copy(&bar(), 2, handle, 4584);
    assert_eq!(wide_word(&copy, 48), handle);
    assert_eq!(word(&copy, 44), 0, "nothing of it spills before its slot");
    assert_eq!(word(&copy, 56), 4584, "nor over the process after it");
    let none = appbar_copy(&bar(), 9, 0, 4584);
    assert_eq!(wide_word(&none, 48), 0, "a message that brings nothing back");
}

#[test]
fn negative_sides_survive_the_round_trip() {
    let left_screen = AppbarData { rect: (-1920, 1032, 0, 1080), ..bar() };
    assert_eq!(rect_read_back(&left_screen.bytes()), Some((-1920, 1032, 0, 1080)));
}

#[test]
fn the_rectangle_is_read_back_from_where_the_tray_leaves_it() {
    let mut section = bar().bytes();
    section[20..24].copy_from_slice(&727i32.to_le_bytes());
    section[28..32].copy_from_slice(&775i32.to_le_bytes());
    assert_eq!(rect_read_back(&section), Some((0, 727, 1280, 775)));
    assert_eq!(rect_read_back(&section[..39]), None, "a short section");
    let mut foreign = section;
    foreign[0] = 48;
    assert_eq!(rect_read_back(&foreign), None, "not appbar data any more");
}

#[test]
fn a_held_tray_sends_the_bars_messages_straight_to_explorers() {
    assert_eq!(appbar_route(true, || Some(0x0001_00A4)), AppbarRoute::Direct(0x0001_00A4));
    assert_eq!(appbar_route(true, || None), AppbarRoute::Fallback, "no Explorer tray found");
    let never_asked = || -> Option<isize> { panic!("Explorer's tray is looked for only while held") };
    assert_eq!(appbar_route(false, never_asked), AppbarRoute::Shell);
}
