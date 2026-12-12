//! The probe icon a take sends through Hexway's own tray, to check that what
//! shell32 builds still reads as the layouts the tray decodes, and that
//! Explorer still takes what the tray passes on: a hidden icon of Hexway's
//! own window, added, asked where it is, and deleted. Explorer binds an
//! icon's GUID to the program that first added it and refuses that GUID from
//! any other path, so the GUID is Hexway's own, made from its program's path:
//! an installed copy and a build elsewhere never share one. The tray knows
//! the probe's payloads by that GUID, keeps them out of the model, and notes
//! what it decoded of each and what Explorer answered. Pure; the calls are
//! `platform`'s.

// -- Crate Imports --
use super::admission::Refusal;
use super::icon_message::{GUID_AT as ICON_GUID_AT, IconMessage, TrayCommand, decode_icon_message};
use super::probe_detail::ProbeCalls;
use super::rect_request::{GUID_AT as RECT_GUID_AT, RectRequest, decode_rect_request};
use super::wire::{PayloadKind, guid_at};

/// The probe icon's id beside its GUID.
pub(crate) const PROBE_UID: u32 = 0x4858;
/// The probe icon's state and the mask it sends: hidden.
pub(crate) const PROBE_STATE: u32 = 0x1;
/// Hexway's probe GUID before its program's path is mixed in, in wire order.
const PROBE_BASE: u128 = 0x7AF2_583D_6B0E_C9A1_864F_2D7B_E491_3C5A;
/// The most payloads one probe notes; a probe sends four.
const MOST_NOTED: usize = 8;

/// The probe's GUID for the program at `path`, in wire order: Hexway's own,
/// its last eight bytes mixed with the path, read without regard to ASCII
/// case.
pub(crate) fn probe_guid(path: &[u16]) -> u128 {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    for unit in path {
        let folded = if (0x41..=0x5A).contains(unit) { unit + 0x20 } else { *unit };
        for byte in folded.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
    PROBE_BASE ^ (u128::from(hash) << 64)
}

/// One of the probe's payloads, as the tray decoded it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ProbeSighting {
    Icon(Result<IconMessage, Refusal>),
    Rect(Result<RectRequest, Refusal>),
}

/// The probe's payload in `bytes`, of `kind`, when it names `guid`; any
/// other payload is `None` and goes the usual way.
pub(crate) fn probe_sighting(kind: Option<PayloadKind>, bytes: &[u8], guid: u128) -> Option<ProbeSighting> {
    match kind? {
        PayloadKind::Icon if guid_at(bytes, ICON_GUID_AT) == Some(guid) => Some(ProbeSighting::Icon(decode_icon_message(bytes))),
        PayloadKind::IconRect if guid_at(bytes, RECT_GUID_AT) == Some(guid) => {
            Some(ProbeSighting::Rect(decode_rect_request(bytes)))
        }
        _ => None,
    }
}


/// What the tray noted of one probe, in the order it came.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProbeLook {
    /// Each icon message decoded, with Explorer's answer to its copy: `None`
    /// when none came in time.
    pub(crate) icons: Vec<(Result<IconMessage, Refusal>, Option<usize>)>,
    pub(crate) rects: Vec<Result<RectRequest, Refusal>>,
}

impl ProbeLook {
    pub(crate) const fn new() -> ProbeLook {
        ProbeLook { icons: Vec::new(), rects: Vec::new() }
    }

    /// Note `sighting`, an icon message's with Explorer's `answer`.
    pub(crate) fn note(&mut self, sighting: ProbeSighting, answer: Option<usize>) {
        match sighting {
            ProbeSighting::Icon(decoded) if self.icons.len() < MOST_NOTED => self.icons.push((decoded, answer)),
            ProbeSighting::Rect(decoded) if self.rects.len() < MOST_NOTED => self.rects.push(decoded),
            _ => {}
        }
    }
}

/// How the probe's payloads read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProbeReading {
    /// The add, a rect request and the delete, each as it was sent.
    AsSent,
    /// A payload read other than as it was sent, or not known as the probe's.
    Changed,
    /// A payload whose call shell32 gave up on is not noted yet.
    Pending,
}

/// Which rule of `IconProbe::reading` decided how the probe reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProbeRule {
    /// The add, a rect request and the delete, each as it was sent.
    AsSent,
    /// The tray refused to decode a payload.
    Refused,
    /// No add noted, though shell32's add came back TRUE.
    NoAddBehindTrue,
    /// No add noted, though a rect request was.
    NoAddBeforeRect,
    /// No add noted yet, shell32 having given up on its call.
    NoAddYet,
    /// The add named another owner, id or GUID, or was not hidden.
    AddChanged,
    /// No message after the add, though shell32's delete came back TRUE.
    NoDeleteBehindTrue,
    /// No message after the add yet, shell32 having given up on the delete.
    NoDeleteYet,
    /// The message after the add is not the probe's delete.
    DeleteChanged,
    /// No rect request noted.
    NoRect,
    /// A rect request named another owner, id or GUID.
    RectChanged,
}

impl ProbeRule {
    /// How a probe this rule decided reads.
    pub(crate) fn reading(self) -> ProbeReading {
        match self {
            ProbeRule::AsSent => ProbeReading::AsSent,
            ProbeRule::NoAddYet | ProbeRule::NoDeleteYet => ProbeReading::Pending,
            _ => ProbeReading::Changed,
        }
    }

    /// The rule's name in the probe's trace line.
    pub(crate) fn word(self) -> &'static str {
        match self {
            ProbeRule::AsSent => "as-sent",
            ProbeRule::Refused => "refused",
            ProbeRule::NoAddBehindTrue => "no-add-behind-true",
            ProbeRule::NoAddBeforeRect => "no-add-before-rect",
            ProbeRule::NoAddYet => "no-add-yet",
            ProbeRule::AddChanged => "add-changed",
            ProbeRule::NoDeleteBehindTrue => "no-delete-behind-true",
            ProbeRule::NoDeleteYet => "no-delete-yet",
            ProbeRule::DeleteChanged => "delete-changed",
            ProbeRule::NoRect => "no-rect",
            ProbeRule::RectChanged => "rect-changed",
        }
    }
}

/// What Explorer answered to the probe's add and delete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExplorerAnswer {
    /// TRUE to both.
    Took,
    /// FALSE to either.
    Refused,
    /// No answer to one in time, or one not noted.
    Unanswered,
}

/// One probe: the window that owned the icon, as a 32-bit value, its GUID,
/// how shell32's calls came back, and what the tray noted from the add on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct IconProbe {
    pub(crate) owner: u32,
    pub(crate) guid: u128,
    /// Whether shell32's add and delete came back TRUE. The tray replies to
    /// the probe's payload only once it is noted, so a note missing behind a
    /// TRUE is a payload the tray did not know as the probe's.
    pub(crate) replied: [bool; 2],
    pub(crate) look: ProbeLook,
    /// How each of shell32's calls came back, for the trace.
    pub(crate) calls: ProbeCalls,
    pub(crate) place: ProbePlace,
}

/// Whether Hexway's tray window, the one shell32 sends to, stayed first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProbePlace {
    /// First before each call and after the last, and never demoted.
    Held,
    /// Not first, or demoted, at some point during the probe.
    Lost,
    /// It never stayed first long enough, so the probe was not sent.
    Unsettled,
}

impl IconProbe {
    /// How the probe reads.
    pub(crate) fn reading(&self) -> ProbeReading {
        self.rule().reading()
    }

    /// The rule that decides how the probe reads, judged by content: the
    /// first add, then the icon message after it as the delete, both naming
    /// the owner, the id and the GUID, the add hidden, and every rect request
    /// naming them too. What came before the add is left from the cleanup
    /// delete. A payload the tray refused to decode is a change. A missing
    /// one is pending while shell32 gave up on its call, and a change once
    /// that call came back or a later payload was noted: the tray takes them
    /// in order.
    pub(crate) fn rule(&self) -> ProbeRule {
        let (icons, rects) = (&self.look.icons, &self.look.rects);
        if icons.iter().any(|(decoded, _)| decoded.is_err()) || rects.iter().any(Result::is_err) {
            return ProbeRule::Refused;
        }
        let Some(at) = self.add_at() else {
            return match (self.replied[0], rects.is_empty()) {
                (true, _) => ProbeRule::NoAddBehindTrue,
                (false, false) => ProbeRule::NoAddBeforeRect,
                (false, true) => ProbeRule::NoAddYet,
            };
        };
        let added = matches!(&icons[at].0, Ok(add) if self.names_probe(add) && add.state == Some((PROBE_STATE, PROBE_STATE)));
        if !added {
            return ProbeRule::AddChanged;
        }
        let Some((next, _)) = icons.get(at + 1) else {
            return if self.replied[1] { ProbeRule::NoDeleteBehindTrue } else { ProbeRule::NoDeleteYet };
        };
        if !matches!(next, Ok(delete) if delete.command == TrayCommand::Delete && self.names_probe(delete)) {
            return ProbeRule::DeleteChanged;
        }
        if rects.is_empty() {
            return ProbeRule::NoRect;
        }
        let asked = rects.iter().all(|rect| rect.is_ok_and(|rect| self.names(rect.owner, rect.uid, rect.guid)));
        if asked { ProbeRule::AsSent } else { ProbeRule::RectChanged }
    }

    /// Whether `message` names the owner, the id and the GUID.
    fn names_probe(&self, message: &IconMessage) -> bool {
        self.names(message.owner, message.uid, message.guid)
    }

    /// Whether `owner`, `uid` and `guid` are the probe's.
    fn names(&self, owner: u32, uid: u32, guid: Option<u128>) -> bool {
        owner == self.owner && uid == PROBE_UID && guid == Some(self.guid)
    }

    /// What Explorer answered to the add and the delete after it the tray
    /// passed on.
    pub(crate) fn forwarded(&self) -> ExplorerAnswer {
        let Some(at) = self.add_at() else {
            return ExplorerAnswer::Unanswered;
        };
        let answer = |offset: usize| self.look.icons.get(at + offset).and_then(|(_, answer)| *answer);
        let answers = [answer(0), answer(1)];
        if answers.contains(&Some(0)) {
            ExplorerAnswer::Refused
        } else if answers.contains(&None) {
            ExplorerAnswer::Unanswered
        } else {
            ExplorerAnswer::Took
        }
    }

    /// Where the first add the tray noted is.
    fn add_at(&self) -> Option<usize> {
        self.look.icons.iter().position(|(decoded, _)| decoded.as_ref().is_ok_and(|message| message.command == TrayCommand::Add))
    }
}
