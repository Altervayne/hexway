//! The model of live icons, its limits and its parts: the caps on icons and
//! balloons, the hidden state and the pictures, the version and the focus, a
//! rect request's key, and a message that comes with another process's
//! window. The fixtures are `model_tests`'s.

use super::super::support::{IconPayload, SAFELY_REMOVE, wide};
use super::{CHAT, CHAT_PROGRAM, Facts, SYNC, SYNC_PROGRAM, SYNC_WINDOW, chat, send, sync_guid};
use crate::tray::{Change, ProcessStamp, Refusal, TrayModel, TrayPicture};

#[test]
fn one_process_holds_sixteen_icons_and_the_tray_a_hundred_and_twenty_eight() {
    let (mut facts, mut model) = (Facts::new(), TrayModel::default());
    for uid in 0..16 {
        assert_eq!(send(&mut model, &facts, IconPayload { uid, ..chat(0) }), Ok(()), "icon {uid}");
    }
    assert_eq!(send(&mut model, &facts, IconPayload { uid: 16, ..chat(0) }), Err(Refusal::Flood));
    assert_eq!(send(&mut model, &facts, IconPayload { uid: 3, tip: wide("again"), ..chat(0) }), Ok(()), "a re-add is no new icon");
    for process in 0..8u32 {
        let stamp = ProcessStamp { id: 1000 + process, started: 1 };
        facts.windows.push((0x1000 + process, stamp));
        facts.programs.push((stamp, CHAT_PROGRAM));
        for uid in 0..16 {
            let _ = send(&mut model, &facts, IconPayload { owner: 0x1000 + process, uid, ..chat(0) });
        }
    }
    assert_eq!(model.icons().len(), 128);
    assert_eq!(send(&mut model, &facts, IconPayload { owner: SYNC_WINDOW, path: wide(SYNC_PROGRAM), ..IconPayload::default() }), Err(Refusal::Flood));
    assert!(model.take_tally().count(Refusal::Flood) >= 2);
}

#[test]
fn eight_balloons_are_kept_the_oldest_going_first_and_an_empty_one_clears() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    for uid in 0..9 {
        send(&mut model, &facts, IconPayload { uid, ..chat(0) }).expect("added");
        let balloon = IconPayload { uid, flags: 0x10, info: wide("Done"), info_title: wide("Copy"), ..chat(1) };
        send(&mut model, &facts, balloon).expect("ballooned");
    }
    let with: Vec<u32> = model.icons().iter().filter(|icon| icon.balloon.is_some()).map(|icon| icon.uid).collect();
    assert_eq!(with, (1..9).collect::<Vec<u32>>());
    let note = model.icons()[8].balloon.clone().expect("a balloon");
    assert_eq!((note.title.as_str(), note.text.as_str()), ("Copy", "Done"));
    send(&mut model, &facts, IconPayload { uid: 8, flags: 0x10, info: Vec::new(), ..chat(1) }).expect("cleared");
    assert!(model.icons()[8].balloon.is_none());
}

#[test]
fn the_hidden_state_follows_its_mask_and_a_picture_change_is_only_a_picture() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    send(&mut model, &facts, chat(0)).expect("added");
    model.take_change();
    send(&mut model, &facts, IconPayload { flags: 0x8, state: 1, state_mask: 0, ..chat(1) }).expect("no mask");
    assert!(!model.icons()[0].hidden);
    assert_eq!(model.take_change(), None);
    send(&mut model, &facts, IconPayload { flags: 0x8, state: 1, state_mask: 1, ..chat(1) }).expect("hidden");
    assert!(model.icons()[0].hidden);
    assert_eq!(model.take_change(), Some(Change::Structure));
    let serial = model.icons()[0].picture_serial;
    send(&mut model, &facts, IconPayload { flags: 0x2, icon: 0x4444, ..chat(1) }).expect("a new picture");
    assert_eq!(model.take_change(), Some(Change::Picture));
    assert!(model.icons()[0].picture_serial > serial);
    send(&mut model, &facts, IconPayload { flags: 0x2, icon: 0xDEAD, ..chat(1) }).expect("taken, unreadable");
    assert_eq!(model.icons()[0].picture, TrayPicture::Unavailable);
    send(&mut model, &facts, IconPayload { flags: 0x2, icon: 0, ..chat(1) }).expect("no picture");
    assert_eq!(model.icons()[0].picture, TrayPicture::Unavailable);
}

#[test]
fn the_same_picture_sent_again_is_a_new_picture() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    let same = |command| IconPayload { flags: 0x2, icon: 0x4444, ..chat(command) };
    send(&mut model, &facts, same(0)).expect("added");
    let first = model.icons()[0].picture_serial;
    send(&mut model, &facts, same(1)).expect("the same handle again");
    assert!(model.icons()[0].picture_serial > first, "a new serial, so a new decode");
}

#[test]
fn a_refused_message_never_copies_a_picture() {
    let (facts, mut model) = (Facts::new(), TrayModel::<u32>::default());
    let mut copies = 0;
    let mut counting = |bits: u32| {
        copies += 1;
        Some(bits)
    };
    let stranger = IconPayload { owner: 0x999, ..chat(0) };
    assert_eq!(model.receive(&stranger.bytes(), &facts, &mut counting), Err(Refusal::Owner));
    assert_eq!(model.receive(&chat(1).bytes(), &facts, &mut counting), Err(Refusal::Unknown));
    assert_eq!(copies, 0);
}

#[test]
fn the_version_and_the_focus_are_the_icon_s_own() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    send(&mut model, &facts, chat(0)).expect("added");
    model.take_change();
    send(&mut model, &facts, IconPayload { flags: 0, timeout_or_version: 4, path: Vec::new(), ..chat(4) }).expect("version");
    assert_eq!(model.icons()[0].version, 4);
    assert_eq!(model.take_change(), Some(Change::Structure));
    send(&mut model, &facts, IconPayload { flags: 0, timeout_or_version: 4, path: Vec::new(), ..chat(4) }).expect("same");
    assert_eq!(model.take_change(), None, "the same version changes nothing");
    let before = model.icons()[0].focus_asked;
    send(&mut model, &facts, IconPayload { flags: 0, path: Vec::new(), ..chat(3) }).expect("focus");
    assert!(model.icons()[0].focus_asked > before);
}

#[test]
fn a_rect_request_finds_its_icon_by_key() {
    let (facts, mut model) = (Facts::new(), TrayModel::default());
    send(&mut model, &facts, sync_guid(0, SYNC_WINDOW, SYNC_PROGRAM)).expect("added");
    let guid = u128::from_le_bytes(SAFELY_REMOVE);
    assert!(model.find(0, 0, Some(guid)).is_some());
    assert!(model.find(SYNC_WINDOW, 1, None).is_none(), "a GUID icon is named by its GUID");
}

#[test]
fn a_message_that_comes_with_another_process_s_window_is_refused() {
    let (mut facts, mut model) = (Facts::new(), TrayModel::default());
    facts.sender = Some(SYNC.id);
    assert_eq!(send(&mut model, &facts, chat(0)), Err(Refusal::Sender), "Sync's window, Chat's icon");
    facts.sender = Some(CHAT.id);
    assert_eq!(send(&mut model, &facts, chat(0)), Ok(()));
    facts.sender = Some(SYNC.id);
    assert_eq!(send(&mut model, &facts, chat(2)), Err(Refusal::Sender), "nor may it delete Chat's");
    assert_eq!(model.icons().len(), 1);
}
