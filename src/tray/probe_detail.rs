//! The probe icon's detail for the shell trace: whether Hexway's tray stayed
//! first, how each of shell32's calls came back, what the tray noted of each
//! payload and whether it named the probe, and the rule that decided how the
//! probe reads. Pure; the calls and the trace are `platform`'s.

// -- Crate Imports --
use super::admission::Refusal;
use super::icon_message::{IconMessage, TrayCommand};
use super::rect_request::RectRequest;
use super::self_probe::{IconProbe, PROBE_UID, ProbePlace};

/// How shell32's four calls of one probe came back: for each, the error it
/// left, the thread's last error or the rect request's HRESULT, or `None`
/// when it came back TRUE. Beside them, the first `Shell_TrayWnd` just
/// before the add, by its handle bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProbeCalls {
    pub(crate) cleanup: Option<u32>,
    pub(crate) add: Option<u32>,
    pub(crate) rect: Option<u32>,
    pub(crate) delete: Option<u32>,
    pub(crate) first_at_add: Option<usize>,
}

/// The probe's part of its trace line: its place, the rule, the calls, then
/// the notes in the order each kind came.
pub(crate) fn probe_notes_detail(probe: &IconProbe) -> String {
    let calls = &probe.calls;
    let call = |name: &str, error: Option<u32>| match error {
        None => format!("{name} ok"),
        Some(code) => format!("{name} failed 0x{code:X}"),
    };
    let first = calls.first_at_add.map_or_else(|| "none".to_owned(), |bits| format!("0x{bits:X}"));
    let mut notes: Vec<String> = probe.look.icons.iter().map(|(decoded, answer)| icon_note(probe, decoded, *answer)).collect();
    notes.extend(probe.look.rects.iter().map(|decoded| rect_note(probe, decoded)));
    let notes = if notes.is_empty() { "none".to_owned() } else { notes.join(", ") };
    format!(
        "place {}, rule {}; calls: {}, {}, {}, {}, first tray at add {first}; notes: {notes}",
        place_word(probe.place),
        probe.rule().word(),
        call("cleanup", calls.cleanup),
        call("add", calls.add),
        call("rect", calls.rect),
        call("delete", calls.delete),
    )
}

fn icon_note(probe: &IconProbe, decoded: &Result<IconMessage, Refusal>, answer: Option<usize>) -> String {
    let answer = answer.map_or_else(|| "none".to_owned(), |answer| answer.to_string());
    match decoded {
        Ok(message) => format!(
            "{} ({}, answer {answer})",
            command_word(message.command),
            matched(probe, message.owner, message.uid, message.guid)
        ),
        Err(refusal) => format!("icon refused {} (answer {answer})", refusal.word()),
    }
}

fn rect_note(probe: &IconProbe, decoded: &Result<RectRequest, Refusal>) -> String {
    match decoded {
        Ok(rect) => format!("rect ({})", matched(probe, rect.owner, rect.uid, rect.guid)),
        Err(refusal) => format!("rect refused {}", refusal.word()),
    }
}

/// Which of `owner`, `uid` and `guid` are the probe's.
fn matched(probe: &IconProbe, owner: u32, uid: u32, guid: Option<u128>) -> String {
    let word = |same: bool| if same { "yes" } else { "no" };
    format!("owner {}, uid {}, guid {}", word(owner == probe.owner), word(uid == PROBE_UID), word(guid == Some(probe.guid)))
}

fn command_word(command: TrayCommand) -> &'static str {
    match command {
        TrayCommand::Add => "add",
        TrayCommand::Modify => "modify",
        TrayCommand::Delete => "delete",
        TrayCommand::SetFocus => "set-focus",
        TrayCommand::SetVersion => "set-version",
    }
}

fn place_word(place: ProbePlace) -> &'static str {
    match place {
        ProbePlace::Held => "held",
        ProbePlace::Lost => "lost",
        ProbePlace::Unsettled => "unsettled",
    }
}
