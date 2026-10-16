//! Why a tray message is refused, how many of each were, and the owner
//! rule: an icon's owner window must belong to a live process, and to the
//! sending process when that is known, so no app can register an icon in
//! another app's name and have its clicks land there. Which process owns a
//! window is asked through `owner_process`, the seam a real tray window
//! fills with the system's answer and the tests with a table.

// -- Crate Imports --
use super::icon_message::{IconMessage, TrayCommand};

/// Why a message was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Too short, too long, or an inner size the layout does not know.
    Size,
    Signature,
    /// A command or rect part outside the known codes.
    Command,
    /// A version other than 0, 3 or 4.
    Version,
    /// A callback below `WM_USER`.
    Callback,
    /// `NIF_GUID` with a nil GUID.
    NilGuid,
    /// The owner window is no live process's, or a GUID icon was added with
    /// no owner at all.
    Owner,
    /// The owner window belongs to another process than the sender.
    Sender,
    /// A GUID icon another live process added, or reached with no owner
    /// window to tell who sends.
    Binding,
    /// The program the sender names is not the one its owner window's
    /// process runs.
    Program,
    /// A change or a delete for an icon the tray does not hold.
    Unknown,
    /// One process's icons or badges, or every icon or badge, at the cap.
    Flood,
    /// A progress state outside the known flags, or a value past 65535.
    Progress,
    /// A badge for a window that is no tracked top-level window of a live
    /// process other than Hexway.
    BadgeWindow,
    /// An overlay icon that cannot be read or is larger than allowed: taken
    /// as a clear.
    Overlay,
    /// A shared section that does not map, or whose contents run past its
    /// region or the layout's bounds.
    Section,
}

impl Refusal {
    const ALL: [Refusal; 16] = [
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
        Refusal::Progress,
        Refusal::BadgeWindow,
        Refusal::Overlay,
        Refusal::Section,
    ];

    /// The reason as the error stream names it.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Refusal::Size => "size",
            Refusal::Signature => "signature",
            Refusal::Command => "command",
            Refusal::Version => "version",
            Refusal::Callback => "callback",
            Refusal::NilGuid => "guid",
            Refusal::Owner => "owner",
            Refusal::Sender => "sender",
            Refusal::Binding => "binding",
            Refusal::Program => "program",
            Refusal::Unknown => "unknown icon",
            Refusal::Flood => "flood",
            Refusal::Progress => "progress",
            Refusal::BadgeWindow => "badge window",
            Refusal::Overlay => "overlay icon",
            Refusal::Section => "section",
        }
    }

    fn index(self) -> usize {
        Refusal::ALL.iter().position(|reason| *reason == self).unwrap_or(0)
    }
}

/// How many messages were refused, by reason: counts only, never an app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RefusalTally {
    counts: [u32; Refusal::ALL.len()],
}

impl RefusalTally {
    pub(crate) fn note(&mut self, refusal: Refusal) {
        let count = &mut self.counts[refusal.index()];
        *count = count.saturating_add(1);
    }

    /// Add `other`'s counts to these.
    pub(crate) fn absorb(&mut self, other: RefusalTally) {
        for (count, more) in self.counts.iter_mut().zip(other.counts) {
            *count = count.saturating_add(more);
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.counts.iter().all(|count| *count == 0)
    }

    pub(crate) fn count(&self, refusal: Refusal) -> u32 {
        self.counts[refusal.index()]
    }

    /// Each reason with a refusal, and how many, in a fixed order.
    pub(crate) fn reasons(&self) -> Vec<(&'static str, u32)> {
        Refusal::ALL
            .into_iter()
            .filter(|reason| self.count(*reason) > 0)
            .map(|reason| (reason.word(), self.count(reason)))
            .collect()
    }
}

/// Whether `message` may be acted on, given the sending process when it is
/// known and `owner_process`, the process a window belongs to while it is
/// alive.
pub(crate) fn admit(
    message: &IconMessage,
    sender: Option<u32>,
    owner_process: &dyn Fn(u32) -> Option<u32>,
) -> Result<(), Refusal> {
    if message.owner == 0 {
        // Only an icon already named by its GUID may be reached without its
        // owner, and never added so. No sender is checked here: whether the
        // sender is the process that added the GUID is the tray model's
        // question, answered against the program each `NIM_ADD` named.
        return match (message.command, message.guid) {
            (TrayCommand::Add, _) | (_, None) => Err(Refusal::Owner),
            _ => Ok(()),
        };
    }
    let owner = owner_process(message.owner).ok_or(Refusal::Owner)?;
    match sender {
        Some(sender) if sender != owner => Err(Refusal::Sender),
        _ => Ok(()),
    }
}
