//! The layouts real senders write: every message shape shell32 sends
//! decodes to exactly what the app set, field for field.

use super::support::{IconPayload, SAFELY_REMOVE, rect_payload, wide};
use crate::tray::{RectPart, TrayCommand, decode_icon_message, decode_rect_request, rect_reply};

fn shown(lines: &Option<Vec<crate::ui::copy::ShownText>>) -> Vec<String> {
    lines.iter().flatten().map(|line| line.as_str().to_owned()).collect()
}

#[test]
fn the_sizes_match_the_proven_payloads() {
    use crate::tray::icon_message::{DATA_SIZE, HEADER_AND_DATA, WITH_PATH};
    use crate::tray::rect_request::REQUEST_SIZE;
    assert_eq!((DATA_SIZE, HEADER_AND_DATA, WITH_PATH, REQUEST_SIZE), (956, 964, 1484, 40));
}

#[test]
fn a_legacy_add_carries_its_callback_icon_tip_and_program() {
    let message = decode_icon_message(&IconPayload::default().bytes()).expect("a legacy add");
    assert_eq!(message.command, TrayCommand::Add);
    assert_eq!((message.owner, message.uid), (0x0004_0A2C, 1));
    assert_eq!(message.callback, Some(0x0401));
    assert_eq!(message.icon, Some(0x1234_5678));
    assert_eq!(shown(&message.tip), ["Sync"]);
    assert_eq!((message.guid, message.state, message.balloon.clone(), message.version), (None, None, None, None));
    assert!(!message.shows_tip);
    assert_eq!(message.program.as_ref().map(|path| path.as_str()), Some("C:\\proto\\tray_app.exe"));
}

#[test]
fn a_version_four_icon_asks_for_its_tip_and_sets_its_version() {
    let add = IconPayload { uid: 2, flags: 0x87, ..IconPayload::default() };
    assert!(decode_icon_message(&add.bytes()).expect("an add").shows_tip);
    let version = IconPayload {
        command: 4,
        uid: 2,
        flags: 0,
        timeout_or_version: 4,
        path: Vec::new(),
        ..IconPayload::default()
    };
    let message = decode_icon_message(&version.bytes()).expect("a version");
    assert_eq!((message.command, message.version), (TrayCommand::SetVersion, Some(4)));
    assert_eq!((message.callback, message.icon, message.tip.clone()), (None, None, None));
    assert_eq!(message.program, None, "only an add names its program");
}

#[test]
fn a_guid_icon_keeps_its_owner_and_id() {
    let add = IconPayload { uid: 3, flags: 0xA7, guid: SAFELY_REMOVE, ..IconPayload::default() };
    let message = decode_icon_message(&add.bytes()).expect("a GUID add");
    assert_eq!(message.guid, Some(u128::from_le_bytes(SAFELY_REMOVE)));
    assert_eq!((message.owner, message.uid), (0x0004_0A2C, 3));
    let explorer = IconPayload {
        uid: 1226,
        flags: 0xA7,
        callback: 0x04CA,
        guid: SAFELY_REMOVE,
        tip: wide("Safely Remove Hardware and Eject Media"),
        path: wide("{F38BF404-1D43-42F2-9305-67DE0B28FC23}\\explorer.exe"),
        ..IconPayload::default()
    };
    let message = decode_icon_message(&explorer.bytes()).expect("Explorer's own icon");
    assert_eq!((message.uid, message.callback), (1226, Some(0x04CA)));
    assert_eq!(message.program.map(|path| path.as_str().to_owned()).as_deref(), Some("{F38BF404-1D43-42F2-9305-67DE0B28FC23}\\explorer.exe"));
}

#[test]
fn a_balloon_arrives_as_data_with_its_timeout() {
    let balloon = IconPayload {
        command: 1,
        uid: 2,
        flags: 0x10,
        info: wide("2 files synced"),
        info_title: wide("Sync"),
        info_flags: 1,
        timeout_or_version: 10_000,
        path: Vec::new(),
        ..IconPayload::default()
    };
    let message = decode_icon_message(&balloon.bytes()).expect("a balloon");
    let shown = message.balloon.expect("the balloon");
    assert_eq!((shown.title.as_str(), shown.text.as_str()), ("Sync", "2 files synced"));
    assert_eq!((shown.flags, shown.timeout_milliseconds, shown.icon), (1, 10_000, None));
    assert_eq!((message.tip, message.callback, message.icon), (None, None, None));
}

#[test]
fn a_modify_reads_only_the_fields_its_flags_name() {
    let tip = IconPayload { command: 1, flags: 0x4, tip: wide("Paused"), ..IconPayload::default() };
    let message = decode_icon_message(&tip.bytes()).expect("a tip");
    assert_eq!(shown(&message.tip), ["Paused"]);
    assert_eq!((message.callback, message.icon, message.state), (None, None, None));
    let state = IconPayload { command: 1, uid: 4, flags: 0x8, state: 1, state_mask: 1, ..IconPayload::default() };
    let message = decode_icon_message(&state.bytes()).expect("a state");
    assert_eq!((message.state, message.tip), (Some((1, 1)), None));
}

#[test]
fn a_delete_names_its_icon_and_nothing_else() {
    let by_guid = IconPayload { command: 2, flags: 0x20, guid: SAFELY_REMOVE, ..IconPayload::default() };
    let message = decode_icon_message(&by_guid.bytes()).expect("a delete");
    assert_eq!(message.command, TrayCommand::Delete);
    assert!(message.guid.is_some() && message.callback.is_none() && message.tip.is_none());
    let focus = IconPayload { command: 3, flags: 0, ..IconPayload::default() };
    assert_eq!(decode_icon_message(&focus.bytes()).map(|message| message.command), Ok(TrayCommand::SetFocus));
}

#[test]
fn a_rect_request_names_its_part_and_icon() {
    let by_id = decode_rect_request(&rect_payload(2, 0x0004_0A2C, 7, [0; 16])).expect("by id");
    assert_eq!((by_id.part, by_id.owner, by_id.uid, by_id.guid), (RectPart::Size, 0x0004_0A2C, 7, None));
    let by_guid = decode_rect_request(&rect_payload(1, 0, 0, SAFELY_REMOVE)).expect("by GUID");
    assert_eq!((by_guid.part, by_guid.guid), (RectPart::Position, Some(u128::from_le_bytes(SAFELY_REMOVE))));
}

#[test]
fn the_replies_build_the_rect_the_app_read_back() {
    let rect = (100, 700, 216, 1416);
    assert_eq!(rect_reply(RectPart::Position, rect), 100 | (700 << 16));
    assert_eq!(rect_reply(RectPart::Size, rect), 116 | (716 << 16));
    let left_of_main = (-1920, -8, -1904, 8);
    let position = rect_reply(RectPart::Position, left_of_main);
    assert_eq!(((position & 0xFFFF) as u16 as i16, (position >> 16) as u16 as i16), (-1920, -8));
}
