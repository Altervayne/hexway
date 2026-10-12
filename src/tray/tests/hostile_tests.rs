//! The hostile corpus: sizes short and long, wrong signatures, codes out of
//! range, inner sizes that lie, strings with no end, characters that break
//! or turn text around, callbacks that would close another app, and floods.
//! Every one is refused or read within its arrays, and nothing panics.

use super::support::{IconPayload, rect_payload, wide};
use crate::tray::{Refusal, RefusalTally, decode_icon_message, decode_rect_request};

fn refusal(payload: &IconPayload) -> Option<Refusal> {
    decode_icon_message(&payload.bytes()).err()
}

#[test]
fn a_payload_short_or_long_is_refused_by_its_size() {
    for length in [0, 1, 8, 963] {
        assert_eq!(decode_icon_message(&vec![0x23; length]).err(), Some(Refusal::Size), "{length} bytes");
        assert_eq!(refusal(&IconPayload { length, ..IconPayload::default() }), Some(Refusal::Size), "{length} bytes");
    }
    let long = IconPayload { length: 8193, ..IconPayload::default() };
    assert_eq!(refusal(&long), Some(Refusal::Size));
    for length in [964, 1483, 1484, 8192] {
        assert!(decode_icon_message(&IconPayload { length, ..IconPayload::default() }.bytes()).is_ok(), "{length} bytes");
    }
    let no_path = decode_icon_message(&IconPayload { length: 1483, ..IconPayload::default() }.bytes()).expect("no path");
    assert_eq!(no_path.program, None, "a path that did not arrive whole is not read");
}

#[test]
fn a_wrong_signature_or_command_is_refused() {
    for signature in [0, 0x3475_3424, 0x2334_7534, u32::MAX] {
        assert_eq!(refusal(&IconPayload { signature, ..IconPayload::default() }), Some(Refusal::Signature));
    }
    for command in 0..=4 {
        assert_eq!(refusal(&IconPayload { command, ..IconPayload::default() }), None, "command {command}");
    }
    for command in [5, 6, 0x8000_0000, u32::MAX] {
        assert_eq!(refusal(&IconPayload { command, ..IconPayload::default() }), Some(Refusal::Command));
    }
}

#[test]
fn an_inner_size_the_layout_does_not_know_is_refused() {
    for size in [0, 88, 504, 936, 952, 955, 957, 976, u32::MAX] {
        assert_eq!(refusal(&IconPayload { size, ..IconPayload::default() }), Some(Refusal::Size), "inner size {size}");
    }
}

#[test]
fn a_version_outside_zero_three_and_four_is_refused() {
    for version in [0, 3, 4] {
        let payload = IconPayload { command: 4, timeout_or_version: version, ..IconPayload::default() };
        assert_eq!(refusal(&payload), None, "version {version}");
    }
    for version in [1, 2, 5, u32::MAX] {
        let payload = IconPayload { command: 4, timeout_or_version: version, ..IconPayload::default() };
        assert_eq!(refusal(&payload), Some(Refusal::Version));
    }
    let not_a_version = IconPayload { command: 1, timeout_or_version: 9, ..IconPayload::default() };
    assert_eq!(refusal(&not_a_version), None, "only a version command reads it as one");
}

#[test]
fn a_callback_below_wm_user_is_refused_and_an_unnamed_one_is_never_read() {
    for message in [0x0010, 0x0002, 0x0111, 0x03FF] {
        assert_eq!(refusal(&IconPayload { callback: message, ..IconPayload::default() }), Some(Refusal::Callback));
    }
    for message in [0x0400, 0x8001, 0xC123] {
        assert_eq!(refusal(&IconPayload { callback: message, ..IconPayload::default() }), None);
    }
    let unnamed = IconPayload { flags: 0x6, callback: 0x0010, ..IconPayload::default() };
    assert_eq!(decode_icon_message(&unnamed.bytes()).map(|message| message.callback), Ok(None));
}

#[test]
fn a_nil_guid_named_by_its_flag_is_refused() {
    let nil = IconPayload { flags: 0x27, guid: [0; 16], ..IconPayload::default() };
    assert_eq!(refusal(&nil), Some(Refusal::NilGuid));
    let unnamed = IconPayload { flags: 0x7, guid: [0xFF; 16], ..IconPayload::default() };
    assert_eq!(decode_icon_message(&unnamed.bytes()).map(|message| message.guid), Ok(None));
}

#[test]
fn unknown_flag_bits_are_ignored() {
    let flags = 0xFFFF_FF00 | 0x7;
    assert!(decode_icon_message(&IconPayload { flags, ..IconPayload::default() }.bytes()).is_ok());
}

#[test]
fn strings_with_no_end_stop_at_their_arrays() {
    let payload = IconPayload {
        flags: 0x17,
        tip: vec![u16::from(b'T'); 200],
        info: vec![u16::from(b'I'); 300],
        info_title: vec![u16::from(b'H'); 100],
        path: vec![u16::from(b'P'); 400],
        ..IconPayload::default()
    };
    let message = decode_icon_message(&payload.bytes()).expect("unterminated strings");
    let tip = message.tip.expect("a tip");
    assert_eq!(tip[0].as_str().chars().count(), 128);
    let balloon = message.balloon.expect("a balloon");
    assert_eq!(balloon.text.as_str().chars().count(), 256);
    assert_eq!(balloon.title.as_str().chars().count(), 64);
    assert_eq!(message.program.map(|path| path.as_str().chars().count()), Some(260));
}

#[test]
fn broken_and_reordering_characters_never_reach_the_text() {
    let mut tip = vec![0xD800, u16::from(b'a'), 0xDC00];
    tip.extend(wide("\u{202E}evil\u{2066}\u{0007}"));
    let message = decode_icon_message(&IconPayload { tip, ..IconPayload::default() }.bytes()).expect("a tip");
    let line = message.tip.expect("a tip")[0].as_str().to_owned();
    assert_eq!(line, "\u{FFFD}a\u{FFFD}evil");
}

#[test]
fn a_tooltip_of_nine_lines_keeps_four() {
    let tip = wide("1\n2\n3\n4\n5\n6\n7\n8\n9");
    let message = decode_icon_message(&IconPayload { tip, ..IconPayload::default() }.bytes()).expect("a tip");
    assert_eq!(message.tip.map(|lines| lines.len()), Some(4));
}

#[test]
fn a_flood_of_modifies_and_of_noise_is_read_without_a_panic() {
    let modify = IconPayload { command: 1, flags: 0x4, ..IconPayload::default() }.bytes();
    for _ in 0..10_000 {
        assert!(decode_icon_message(&modify).is_ok());
    }
    let mut tally = RefusalTally::default();
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    for _ in 0..2_000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let length = (seed % 9_000) as usize;
        let mut noise = IconPayload::default().bytes();
        noise.resize(length, 0);
        for (index, byte) in noise.iter_mut().enumerate() {
            if (seed >> (index % 61)) & 1 == 1 {
                *byte = (seed >> (index % 56)) as u8;
            }
        }
        if let Err(refused) = decode_icon_message(&noise) {
            tally.note(refused);
        }
        if let Err(refused) = decode_rect_request(&noise) {
            tally.note(refused);
        }
    }
    assert!(tally.count(Refusal::Size) > 0);
}

#[test]
fn a_rect_request_that_lies_is_refused() {
    let request = rect_payload(1, 5, 7, [0; 16]);
    assert_eq!(decode_rect_request(&request[..39]).err(), Some(Refusal::Size));
    let mut long = request.clone();
    long.resize(8193, 0);
    assert_eq!(decode_rect_request(&long).err(), Some(Refusal::Size));
    let mut signature = request.clone();
    signature[0] = 0;
    assert_eq!(decode_rect_request(&signature).err(), Some(Refusal::Signature));
    for part in [0, 3, u32::MAX] {
        assert_eq!(decode_rect_request(&rect_payload(part, 5, 7, [0; 16])).err(), Some(Refusal::Command));
    }
    for size in [0u32, 31, 33, 40] {
        let mut lying = request.clone();
        lying[8..12].copy_from_slice(&size.to_le_bytes());
        assert_eq!(decode_rect_request(&lying).err(), Some(Refusal::Size), "identifier size {size}");
    }
}
