//! The probe icon's payloads as shell32 writes them, then mutated one byte at
//! a time: a byte the tray reads for the probe changed makes the probe read
//! as not sent, any other leaves it whole, and nothing panics. The appbar
//! copy's shared section, mutated the same way, reads back changed or not at
//! all. The probe reads by content, a missing payload pending only while
//! shell32 gave up on its call, and each way it reads names the rule that
//! decided it, which its trace detail says beside its calls and notes. The
//! probe's GUID is Hexway's own per program path.

use super::support::{IconPayload, rect_payload, wide};
use crate::tray::{
    AppbarData, ExplorerAnswer, IconProbe, PROBE_STATE, PROBE_UID, PayloadKind, ProbeCalls, ProbeLook, ProbePlace, ProbeReading,
    ProbeRule, ProbeSighting, probe_guid, probe_notes_detail, probe_sighting, rect_read_back,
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
            look.note(sighting, Some(answer));
        }
    }
    IconProbe { owner: OWNER, guid: guid(), replied: [true, true], look, calls: ProbeCalls::default(), place: ProbePlace::Held }
}

fn reads(probe: &IconProbe) -> bool {
    probe.reading() == ProbeReading::AsSent
}

/// The probe as the tray notes `sent`, in that order, each payload with
/// Explorer's answer, shell32's add and delete having come back `replied`.
fn noted(sent: &[(PayloadKind, Vec<u8>, Option<usize>)], replied: [bool; 2]) -> IconProbe {
    let mut look = ProbeLook::new();
    for (kind, bytes, answer) in sent {
        if let Some(sighting) = probe_sighting(Some(*kind), bytes, guid()) {
            look.note(sighting, *answer);
        }
    }
    IconProbe { owner: OWNER, guid: guid(), replied, look, calls: ProbeCalls::default(), place: ProbePlace::Held }
}

#[test]
fn the_probe_as_shell32_writes_it_reads_as_sent_and_explorer_s_answers_count() {
    let probe = probe_of(&icon_bytes(0), &rect_bytes(), &icon_bytes(2), 1);
    assert!(reads(&probe) && probe.forwarded() == ExplorerAnswer::Took);
    let refused = probe_of(&icon_bytes(0), &rect_bytes(), &icon_bytes(2), 0);
    assert!(reads(&refused) && refused.forwarded() == ExplorerAnswer::Refused, "Explorer answered FALSE");
    let swapped = probe_of(&icon_bytes(2), &rect_bytes(), &icon_bytes(0), 1);
    assert!(!reads(&swapped), "no delete after the add");
    let mut lost = probe_of(&icon_bytes(0), &rect_bytes(), &icon_bytes(2), 1);
    lost.look.rects.clear();
    assert!(!reads(&lost), "no rect request was heard");
}

#[test]
fn the_probe_reads_by_content_whatever_was_noted_before_its_add() {
    let (add, rect, delete) = (icon_bytes(0), rect_bytes(), icon_bytes(2));
    let late_cleanup = [
        (PayloadKind::Icon, delete.clone(), Some(0)),
        (PayloadKind::Icon, add.clone(), Some(1)),
        (PayloadKind::IconRect, rect.clone(), None),
        (PayloadKind::Icon, delete.clone(), Some(1)),
    ];
    let probe = noted(&late_cleanup, [true, true]);
    assert_eq!(probe.reading(), ProbeReading::AsSent, "a cleanup delete noted after the clear is left aside");
    assert_eq!(probe.forwarded(), ExplorerAnswer::Took, "and so is Explorer's FALSE to it");
    let rect_last = [(PayloadKind::Icon, add.clone(), Some(1)), (PayloadKind::Icon, delete, Some(1)), (PayloadKind::IconRect, rect, None)];
    assert_eq!(noted(&rect_last, [true, true]).reading(), ProbeReading::AsSent, "the rect request noted out of order");
    let twice = [(PayloadKind::Icon, add.clone(), Some(1)), (PayloadKind::Icon, add, Some(1))];
    assert_eq!(noted(&twice, [true, true]).reading(), ProbeReading::Changed, "the message after the add is no delete");
}

#[test]
fn a_probe_short_of_a_payload_is_pending_only_while_shell32_gave_up_on_it() {
    let (add, rect) = (icon_bytes(0), rect_bytes());
    let no_delete = [(PayloadKind::Icon, add.clone(), Some(1)), (PayloadKind::IconRect, rect.clone(), None)];
    let late = noted(&no_delete, [true, false]);
    assert_eq!(late.reading(), ProbeReading::Pending, "the delete may still be noted");
    assert_eq!(late.forwarded(), ExplorerAnswer::Unanswered);
    assert_eq!(noted(&no_delete, [true, true]).reading(), ProbeReading::Changed, "the tray replied to a delete it did not know");
    assert_eq!(noted(&[], [false, false]).reading(), ProbeReading::Pending, "nothing noted yet");
    assert_eq!(noted(&[], [true, false]).reading(), ProbeReading::Changed, "the add went the usual way");
    let rect_alone = [(PayloadKind::IconRect, rect, None)];
    assert_eq!(noted(&rect_alone, [false, false]).reading(), ProbeReading::Changed, "a rect request with no add before it");
    let mut refused = noted(&no_delete, [true, false]);
    refused.look.icons[0].0 = Err(crate::tray::Refusal::Size);
    assert_eq!(refused.reading(), ProbeReading::Changed, "a decode refusal is never waited on");
    let unanswered = noted(&[(PayloadKind::Icon, add, None)], [false, false]);
    assert_eq!(unanswered.forwarded(), ExplorerAnswer::Unanswered, "no answer in time is not a FALSE");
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
        assert_eq!(reads(&probe), !icon_byte_read(index), "add byte {index}");
        let mut mutated = delete.clone();
        mutated[index] ^= 0xFF;
        let probe = probe_of(&add, &rect, &mutated, 1);
        let read = icon_byte_read(index) && !(288..296).contains(&index);
        assert_eq!(reads(&probe), !read, "delete byte {index}");
    }
}

#[test]
fn a_mutated_rect_request_fails_the_probe_unless_the_byte_is_its_unread_zero_word() {
    let (add, rect, delete) = (icon_bytes(0), rect_bytes(), icon_bytes(2));
    for index in 0..rect.len() {
        let mut mutated = rect.clone();
        mutated[index] ^= 0xFF;
        let probe = probe_of(&add, &mutated, &delete, 1);
        assert_eq!(reads(&probe), (12..16).contains(&index), "rect byte {index}");
    }
    for length in [0, 4, 24, 39] {
        assert!(!reads(&probe_of(&add, &rect[..length], &delete, 1)), "{length} bytes");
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

#[test]
fn each_way_a_probe_reads_names_the_rule_that_decided_it() {
    let (add, rect, delete) = (icon_bytes(0), rect_bytes(), icon_bytes(2));
    let whole = [
        (PayloadKind::Icon, add.clone(), Some(1)),
        (PayloadKind::IconRect, rect.clone(), None),
        (PayloadKind::Icon, delete.clone(), Some(1)),
    ];
    let no_delete = [(PayloadKind::Icon, add.clone(), Some(1)), (PayloadKind::IconRect, rect.clone(), None)];
    let no_rect = [(PayloadKind::Icon, add.clone(), Some(1)), (PayloadKind::Icon, delete.clone(), Some(1))];
    let twice = [(PayloadKind::Icon, add.clone(), Some(1)), (PayloadKind::Icon, add.clone(), Some(1))];
    let rows = [
        (noted(&whole, [true, true]), ProbeRule::AsSent),
        (noted(&[], [true, true]), ProbeRule::NoAddBehindTrue),
        (noted(&[(PayloadKind::IconRect, rect.clone(), None)], [false, false]), ProbeRule::NoAddBeforeRect),
        (noted(&[], [false, false]), ProbeRule::NoAddYet),
        (noted(&no_delete, [true, true]), ProbeRule::NoDeleteBehindTrue),
        (noted(&no_delete, [true, false]), ProbeRule::NoDeleteYet),
        (noted(&twice, [true, true]), ProbeRule::DeleteChanged),
        (noted(&no_rect, [true, true]), ProbeRule::NoRect),
    ];
    for (probe, rule) in rows {
        assert_eq!(probe.rule(), rule);
        assert_eq!(probe.reading(), rule.reading(), "{}", rule.word());
    }
    let mut other_owner = noted(&whole, [true, true]);
    other_owner.owner ^= 1;
    assert_eq!(other_owner.rule(), ProbeRule::AddChanged);
    let mut other_rect = noted(&whole, [true, true]);
    other_rect.look.rects[0] = other_rect.look.rects[0].map(|mut request| {
        request.uid ^= 1;
        request
    });
    assert_eq!(other_rect.rule(), ProbeRule::RectChanged);
    let mut refused = noted(&whole, [true, true]);
    refused.look.rects[0] = Err(crate::tray::Refusal::Size);
    assert_eq!(refused.rule(), ProbeRule::Refused);
    assert_eq!((ProbeRule::NoAddYet.reading(), ProbeRule::Refused.reading()), (ProbeReading::Pending, ProbeReading::Changed));
}

#[test]
fn the_probe_detail_says_the_rule_each_call_and_each_note_with_what_it_named() {
    let (add, rect, delete) = (icon_bytes(0), rect_bytes(), icon_bytes(2));
    let sent = [(PayloadKind::Icon, add, Some(1)), (PayloadKind::IconRect, rect, None), (PayloadKind::Icon, delete, None)];
    let mut probe = noted(&sent, [true, false]);
    probe.calls = ProbeCalls { cleanup: Some(0x490), add: None, rect: Some(0x8000_4005), delete: Some(0x5B4), first_at_add: Some(0x1A2B) };
    assert_eq!(
        probe_notes_detail(&probe),
        concat!(
            "place held, rule as-sent; calls: cleanup failed 0x490, add ok, rect failed 0x80004005, delete failed 0x5B4, ",
            "first tray at add 0x1A2B; ",
            "notes: add (owner yes, uid yes, guid yes, answer 1), delete (owner yes, uid yes, guid yes, answer none), ",
            "rect (owner yes, uid yes, guid yes)"
        )
    );
    let mut nothing = noted(&[], [true, true]);
    nothing.owner ^= 1;
    assert_eq!(
        probe_notes_detail(&nothing),
        "place held, rule no-add-behind-true; calls: cleanup ok, add ok, rect ok, delete ok, first tray at add none; notes: none"
    );
    let mut refused = noted(&sent[..1], [true, true]);
    refused.owner ^= 1;
    refused.look.rects.push(Err(crate::tray::Refusal::Signature));
    let detail = probe_notes_detail(&refused);
    assert!(detail.ends_with("notes: add (owner no, uid yes, guid yes, answer 1), rect refused signature"), "{detail}");
    refused.look.icons[0].0 = Err(crate::tray::Refusal::Size);
    assert!(probe_notes_detail(&refused).contains("notes: icon refused size (answer 1), "));
}
