//! The owner rule and the tally: an icon's owner window must be a live
//! process's and the sender's own, a GUID icon may be reached without its
//! owner but never added so, and refusals are counted by reason alone.

use super::support::{IconPayload, SAFELY_REMOVE};
use crate::tray::{IconMessage, Refusal, RefusalTally, admit, decode_icon_message};

/// Windows 0x100 and 0x200 belong to processes 10 and 20; any other is gone.
fn owner_process(window: u32) -> Option<u32> {
    match window {
        0x100 => Some(10),
        0x200 => Some(20),
        _ => None,
    }
}

fn message(payload: IconPayload) -> IconMessage {
    decode_icon_message(&payload.bytes()).expect("a valid payload")
}

#[test]
fn an_owner_in_the_sending_process_is_admitted() {
    let add = message(IconPayload { owner: 0x100, ..IconPayload::default() });
    assert_eq!(admit(&add, Some(10), &owner_process), Ok(()));
    assert_eq!(admit(&add, None, &owner_process), Ok(()), "an unknown sender leaves the owner rule");
}

#[test]
fn another_process_s_window_named_as_owner_is_refused() {
    let add = message(IconPayload { owner: 0x200, ..IconPayload::default() });
    assert_eq!(admit(&add, Some(10), &owner_process), Err(Refusal::Sender));
    let modify = message(IconPayload { command: 1, owner: 0x200, ..IconPayload::default() });
    assert_eq!(admit(&modify, Some(10), &owner_process), Err(Refusal::Sender));
}

#[test]
fn a_window_that_is_gone_owns_nothing() {
    let add = message(IconPayload { owner: 0x300, ..IconPayload::default() });
    assert_eq!(admit(&add, Some(10), &owner_process), Err(Refusal::Owner));
    assert_eq!(admit(&add, None, &owner_process), Err(Refusal::Owner));
}

#[test]
fn a_guid_icon_is_reached_without_its_owner_but_never_added_so() {
    let delete = message(IconPayload { command: 2, owner: 0, flags: 0x20, guid: SAFELY_REMOVE, ..IconPayload::default() });
    assert_eq!(admit(&delete, Some(10), &owner_process), Ok(()));
    let add = message(IconPayload { owner: 0, flags: 0x27, guid: SAFELY_REMOVE, ..IconPayload::default() });
    assert_eq!(admit(&add, Some(10), &owner_process), Err(Refusal::Owner));
    let unnamed = message(IconPayload { command: 1, owner: 0, ..IconPayload::default() });
    assert_eq!(admit(&unnamed, Some(10), &owner_process), Err(Refusal::Owner));
}

#[test]
fn an_owner_less_guid_message_is_admitted_from_any_sender_until_the_model_binds_it() {
    for command in [1, 2, 3, 4] {
        let reached = message(IconPayload { command, owner: 0, flags: 0x20, guid: SAFELY_REMOVE, ..IconPayload::default() });
        assert_eq!(admit(&reached, Some(99), &owner_process), Ok(()), "command {command}: the model checks the sender");
    }
}

#[test]
fn the_tally_counts_by_reason_and_names_no_app() {
    let mut tally = RefusalTally::default();
    for refusal in [Refusal::Size, Refusal::Size, Refusal::Callback, Refusal::Sender] {
        tally.note(refusal);
    }
    assert_eq!(tally.count(Refusal::Size), 2);
    assert_eq!(tally.count(Refusal::Owner), 0);
    assert_eq!(tally.reasons(), [("size", 2), ("callback", 1), ("sender", 1)]);
    let words: Vec<&str> = [
        Refusal::Size,
        Refusal::Signature,
        Refusal::Command,
        Refusal::Version,
        Refusal::Callback,
        Refusal::NilGuid,
        Refusal::Owner,
        Refusal::Sender,
        Refusal::Binding,
        Refusal::Program,
        Refusal::Unknown,
        Refusal::Flood,
    ]
    .into_iter()
    .map(Refusal::word)
    .collect();
    for (index, word) in words.iter().enumerate() {
        assert!(!words[index + 1..].contains(word), "{word} names one reason");
    }
}
