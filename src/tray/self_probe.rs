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
    /// Each icon message decoded, with Explorer's answer to its copy.
    pub(crate) icons: Vec<(Result<IconMessage, Refusal>, usize)>,
    pub(crate) rects: Vec<Result<RectRequest, Refusal>>,
}

impl ProbeLook {
    pub(crate) const fn new() -> ProbeLook {
        ProbeLook { icons: Vec::new(), rects: Vec::new() }
    }

    /// Note `sighting`, an icon message's with Explorer's `answer`.
    pub(crate) fn note(&mut self, sighting: ProbeSighting, answer: usize) {
        match sighting {
            ProbeSighting::Icon(decoded) if self.icons.len() < MOST_NOTED => self.icons.push((decoded, answer)),
            ProbeSighting::Rect(decoded) if self.rects.len() < MOST_NOTED => self.rects.push(decoded),
            _ => {}
        }
    }
}

/// One probe: the window that owned the icon, as a 32-bit value, its GUID,
/// and what the tray noted between the add and the delete.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct IconProbe {
    pub(crate) owner: u32,
    pub(crate) guid: u128,
    pub(crate) look: ProbeLook,
}

impl IconProbe {
    /// Whether the tray read the add, every rect request and the delete as
    /// they were sent: the command, the owner, the id, the GUID, and the
    /// add's hidden state.
    pub(crate) fn reads_as_sent(&self) -> bool {
        let [(Ok(add), _), (Ok(delete), _)] = self.look.icons.as_slice() else {
            return false;
        };
        let names_probe = |message: &IconMessage| {
            message.owner == self.owner && message.uid == PROBE_UID && message.guid == Some(self.guid)
        };
        let added = add.command == TrayCommand::Add && names_probe(add) && add.state == Some((PROBE_STATE, PROBE_STATE));
        let deleted = delete.command == TrayCommand::Delete && names_probe(delete);
        let asked = !self.look.rects.is_empty()
            && self.look.rects.iter().all(|rect| {
                rect.is_ok_and(|rect| rect.owner == self.owner && rect.uid == PROBE_UID && rect.guid == Some(self.guid))
            });
        added && deleted && asked
    }

    /// Whether Explorer answered TRUE to the add and the delete the tray
    /// passed on.
    pub(crate) fn forwarded(&self) -> bool {
        self.look.icons.len() == 2 && self.look.icons.iter().all(|(_, answer)| *answer != 0)
    }
}
