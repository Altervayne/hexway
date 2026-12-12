//! The probe icon's payloads as shell32 writes them, then mutated one byte at
//! a time: a byte the tray reads for the probe changed makes the probe read
//! as not sent, any other leaves it whole, and nothing panics. The appbar
//! copy's shared section, mutated the same way, reads back changed or not at
//! all. The probe's GUID is Hexway's own per program path.

use super::support::{IconPayload, rect_payload, wide};
use crate::tray::{
    AppbarData, IconProbe, PROBE_STATE, PROBE_UID, PayloadKind, ProbeLook, ProbeSighting, probe_guid, probe_sighting, rect_read_back,
};

const OWNER: u32 = 0x0002_04F6;

fn guid() -> u128 {
    probe_guid(&wide("C:\\Program Files\\Hexway\\hexway.exe"))
}

/// The probe's add (command 0) or delete (command 2), as shell32 sends it.
fn icon_bytes(command: u32) -> Vec<u8> {
    let payload = IconPayload {
        command,
        owner: OWNER,
        uid: PROBE_UID,
        flags: 0x28,
        callback: 0,
        icon: 0,
        tip: Vec::new(),
        state: PROBE_STATE,
        state_mask: PROBE_STATE,
        guid: guid().to_le_bytes(),
        path: wide("C:\\Program Files\\Hexway\\hexway.exe"),
        ..IconPayload::default()
    };
    payload.bytes()
}

fn rect_bytes() -> Vec<u8> {
    rect_payload(2, OWNER, PROBE_UID, guid().to_le_bytes())
}

/// The probe as the tray notes it from `add`, `rect` and `delete`, each
/// answered by Explorer with `answer`.
fn probe_of(add: &[u8], rect: &[u8], delete: &[u8], answer: usize) -> IconProbe {
    let mut look = ProbeLook::new();
    for (kind, bytes) in [(PayloadKind::Icon, add), (PayloadKind::IconRect, rect), (PayloadKind::Icon, delete)] {
        if let Some(sighting) = probe_sighting(Some(kind), bytes, guid()) {
            look.note(sighting, answer);
        }
    }
    IconProbe { owner: OWNER, guid: guid(), look }
}

#[test]
fn the_probe_as_shell32_writes_it_reads_as_sent_and_explorer_s_answers_count() {
    let probe = probe_of(&icon_bytes(0), &rect_bytes(), &icon_bytes(2), 1);
    assert!(probe.reads_as_sent() && probe.forwarded());
    let refused = probe_of(&icon_bytes(0), &rect_bytes(), &icon_bytes(2), 0);
    assert!(refused.reads_as_sent() && !refused.forwarded(), "Explorer answered FALSE");
    let swapped = probe_of(&icon_bytes(2), &rect_bytes(), &icon_bytes(0), 1);
    assert!(!swapped.reads_as_sent(), "the delete came first");
    let mut lost = probe_of(&icon_bytes(0), &rect_bytes(), &icon_bytes(2), 1);
    lost.look.rects.clear();
    assert!(!lost.reads_as_sent(), "no rect request was heard");
}

#[test]
fn another_payload_is_never_the_probe() {
    let other = IconPayload::default().bytes();
    assert_eq!(probe_sighting(Some(PayloadKind::Icon), &other, guid()), None);
    assert_eq!(probe_sighting(Some(PayloadKind::Appbar), &icon_bytes(0), guid()), None);
    assert_eq!(probe_sighting(None, &icon_bytes(0), guid()), None);
    assert!(matches!(probe_sighting(Some(PayloadKind::IconRect), &rect_bytes(), guid()), Some(ProbeSighting::Rect(Ok(_)))));
    assert_eq!(probe_sighting(Some(PayloadKind::Icon), &icon_bytes(0)[..900], guid()), None, "short of its GUID");
}

/// Whether byte `index` of the probe's icon message is one the tray reads
/// for it: the signature, command, size, owner, id, the flags' low byte,
/// the state and its mask, and the GUID.
fn icon_byte_read(index: usize) -> bool {
    [0..21, 288..296, 944..960].iter().any(|range| range.contains(&index))
}

#[test]
fn a_mutated_add_or_delete_fails_the_probe_exactly_where_its_bytes_are_read() {
    let (add, rect, delete) = (icon_bytes(0), rect_bytes(), icon_bytes(2));
    for index in 0..add.len() {
        let mut mutated = add.clone();
        mutated[index] ^= 0xFF;
        let probe = probe_of(&mutated, &rect, &delete, 1);
        assert_eq!(probe.reads_as_sent(), !icon_byte_read(index), "add byte {index}");
        let mut mutated = delete.clone();
        mutated[index] ^= 0xFF;
        let probe = probe_of(&add, &rect, &mutated, 1);
        let read = icon_byte_read(index) && !(288..296).contains(&index);
        assert_eq!(probe.reads_as_sent(), !read, "delete byte {index}");
    }
}

#[test]
fn a_mutated_rect_request_fails_the_probe_unless_the_byte_is_its_unread_zero_word() {
    let (add, rect, delete) = (icon_bytes(0), rect_bytes(), icon_bytes(2));
    for index in 0..rect.len() {
        let mut mutated = rect.clone();
        mutated[index] ^= 0xFF;
        let probe = probe_of(&add, &mutated, &delete, 1);
        assert_eq!(probe.reads_as_sent(), (12..16).contains(&index), "rect byte {index}");
    }
    for length in [0, 4, 24, 39] {
        assert!(!probe_of(&add, &rect[..length], &delete, 1).reads_as_sent(), "{length} bytes");
    }
}

#[test]
fn the_probe_s_guid_is_hexway_s_own_per_program_path_whatever_its_case() {
    let installed = probe_guid(&wide("C:\\Program Files\\Hexway\\hexway.exe"));
    assert_eq!(installed, probe_guid(&wide("c:\\program files\\HEXWAY\\Hexway.EXE")));
    assert_ne!(installed, probe_guid(&wide("F:\\Dev\\hexway\\target\\debug\\hexway.exe")));
    assert_eq!(installed as u64, probe_guid(&[]) as u64, "the first eight bytes are Hexway's alone");
    assert_ne!(installed, 0);
}

#[test]
fn a_mutated_section_reads_back_changed_or_not_at_all() {
    let data = AppbarData { window: 7, callback: 0x8001, edge: 3, rect: (0, 1032, 1920, 1080), lparam: 0 };
    let section = data.bytes();
    assert_eq!(rect_read_back(&section), Some(data.rect));
    for index in 0..section.len() {
        let mut mutated = section;
        mutated[index] ^= 0xFF;
        let read = rect_read_back(&mutated);
        if (0..4).contains(&index) || (16..32).contains(&index) {
            assert_ne!(read, Some(data.rect), "byte {index}");
        } else {
            assert_eq!(read, Some(data.rect), "byte {index} is not the size or the rectangle");
        }
    }
    assert_eq!(rect_read_back(&section[..39]), None);
}
