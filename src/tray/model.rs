//! The tray's model of every live icon, owned by the thread that holds the
//! tray role and changed only by the messages apps send it. A message is
//! decoded and admitted first; then the model decides. An add of a key
//! already held by the same process replaces the icon in place, the re-add
//! every app sends after `TaskbarCreated`. A GUID icon is bound to the
//! process and program that added it: no other live process may add,
//! change, delete or re-balloon it, and a message naming it with no owner
//! window is refused, since nothing then says who sends. A window message
//! cannot prove its sender, so the binding is the `NIM_ADD` program and the
//! owner window's process with its start time, as Explorer's own tray binds
//! it; a window the message comes with must belong to that same process. An icon whose
//! owner window is gone, or belongs to another process now, is a ghost:
//! removed whenever the tray looks, and on every message from its process.
//! One process may hold 16 icons and the tray 128; eight balloons are kept.

// -- Crate Imports --
use super::admission::{Refusal, RefusalTally, admit};
use super::icon_message::{IconMessage, TrayCommand, decode_icon_message};
use super::identity::{LiveIconKey, ProcessStamp, TrayFacts};
use super::live_icon::{LiveIcon, TrayPicture, fill};

/// The most live icons one process may hold, and the tray in all.
pub(crate) const MOST_ICONS_PER_PROCESS: usize = 16;
pub(crate) const MOST_ICONS: usize = 128;
/// The most icons with a balloon kept; the oldest goes first.
pub(crate) const MOST_BALLOONS: usize = 8;
/// The serials one tray thread may mint before the next one's start. A
/// picture's key holds its serial and the render device keeps pictures
/// across tray threads, so two threads of one session never share one.
const SERIALS_PER_GENERATION: u64 = 1 << 40;

/// What a change to the model asks of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Change {
    /// Only an icon's picture: one cell repaints.
    Picture,
    /// Anything else: an icon came, went, hid, or changed its words.
    Structure,
}

/// Every live icon, in arrival order.
pub(crate) struct TrayModel<P> {
    icons: Vec<LiveIcon<P>>,
    arrivals: u64,
    /// The source of picture and balloon serials.
    serials: u64,
    tally: RefusalTally,
    /// What changed since the bar last took the model.
    change: Option<Change>,
}

impl<P> Default for TrayModel<P> {
    fn default() -> TrayModel<P> {
        TrayModel { icons: Vec::new(), arrivals: 0, serials: 0, tally: RefusalTally::default(), change: None }
    }
}

impl<P> TrayModel<P> {
    /// An empty model for the tray thread of `generation` (its role epoch):
    /// its serials start past every one an earlier thread could mint.
    pub(crate) fn of_generation(generation: u64) -> TrayModel<P> {
        TrayModel { serials: generation.saturating_mul(SERIALS_PER_GENERATION), ..TrayModel::default() }
    }
}

impl<P: Clone> TrayModel<P> {
    pub(crate) fn icons(&self) -> &[LiveIcon<P>] {
        &self.icons
    }

    /// The refusals counted since the last take, leaving none.
    pub(crate) fn take_tally(&mut self) -> RefusalTally {
        std::mem::take(&mut self.tally)
    }

    /// What changed since the last take, leaving nothing.
    pub(crate) fn take_change(&mut self) -> Option<Change> {
        self.change.take()
    }

    /// The icon a rect request or a click names.
    pub(crate) fn find(&self, owner: u32, uid: u32, guid: Option<u128>) -> Option<&LiveIcon<P>> {
        let key = LiveIconKey::of(owner, uid, guid);
        self.icons.iter().find(|icon| icon.key == key)
    }

    /// Take one icon message's bytes. `copy_picture` makes the tray's own
    /// copy of a picture handle, and is asked only for a message the model
    /// takes. The error is what the app hears as a refusal.
    pub(crate) fn receive(
        &mut self,
        bytes: &[u8],
        facts: &dyn TrayFacts,
        copy_picture: &mut dyn FnMut(u32) -> Option<P>,
    ) -> Result<(), Refusal> {
        let taken = self.take_bytes(bytes, facts, copy_picture);
        if let Err(refusal) = taken {
            self.tally.note(refusal);
        }
        taken
    }

    /// Remove every ghost. Returns whether any went.
    pub(crate) fn prune(&mut self, facts: &dyn TrayFacts) -> bool {
        self.prune_where(facts, |_| true)
    }

    fn take_bytes(
        &mut self,
        bytes: &[u8],
        facts: &dyn TrayFacts,
        copy_picture: &mut dyn FnMut(u32) -> Option<P>,
    ) -> Result<(), Refusal> {
        let message = decode_icon_message(bytes)?;
        let owner_process = |window: u32| facts.owner_of(window).map(|stamp| stamp.id);
        admit(&message, facts.sender(), &owner_process)?;
        let stamp = facts.owner_of(message.owner).filter(|_| message.owner != 0);
        if let Some(stamp) = stamp {
            self.prune_where(facts, |icon| icon.process.id == stamp.id);
        }
        let key = LiveIconKey::of(message.owner, message.uid, message.guid);
        match (message.command, stamp) {
            (TrayCommand::Add, Some(stamp)) => self.add(&message, key, stamp, facts, copy_picture),
            (TrayCommand::Add, None) => Err(Refusal::Owner),
            (_, stamp) => self.change(&message, key, stamp, facts, copy_picture),
        }
    }

    fn add(
        &mut self,
        message: &IconMessage,
        key: LiveIconKey,
        stamp: ProcessStamp,
        facts: &dyn TrayFacts,
        copy_picture: &mut dyn FnMut(u32) -> Option<P>,
    ) -> Result<(), Refusal> {
        match &message.program {
            Some(program) if !facts.runs_program(stamp, program) => return Err(Refusal::Program),
            None if message.guid.is_some() => return Err(Refusal::Binding),
            _ => {}
        }
        if let Some(index) = self.position(key) {
            let holder = &self.icons[index];
            if holder.process == stamp {
                let icon = &mut self.icons[index];
                icon.owner = message.owner;
                icon.program = message.program.clone().or(icon.program.take());
                let filled = fill(icon, message, &mut self.serials, copy_picture);
                self.mark(filled);
                self.cap_balloons();
                return Ok(());
            }
            if facts.owner_of(holder.owner) == Some(holder.process) {
                return Err(Refusal::Binding);
            }
            self.icons.remove(index);
            self.mark(Some(Change::Structure));
        }
        let of_process = self.icons.iter().filter(|icon| icon.process == stamp).count();
        if of_process >= MOST_ICONS_PER_PROCESS || self.icons.len() >= MOST_ICONS {
            return Err(Refusal::Flood);
        }
        let mut icon = LiveIcon {
            key,
            owner: message.owner,
            uid: message.uid,
            process: stamp,
            program: message.program.clone(),
            version: 0,
            callback: None,
            picture: TrayPicture::Unavailable,
            picture_serial: 0,
            tip: Vec::new(),
            shows_tip: false,
            hidden: false,
            balloon: None,
            focus_asked: 0,
            arrival: self.arrivals,
        };
        self.arrivals += 1;
        fill(&mut icon, message, &mut self.serials, copy_picture);
        self.icons.push(icon);
        self.mark(Some(Change::Structure));
        self.cap_balloons();
        Ok(())
    }

    fn change(
        &mut self,
        message: &IconMessage,
        key: LiveIconKey,
        stamp: Option<ProcessStamp>,
        facts: &dyn TrayFacts,
        copy_picture: &mut dyn FnMut(u32) -> Option<P>,
    ) -> Result<(), Refusal> {
        let Some(index) = self.position(key) else {
            return Err(Refusal::Unknown);
        };
        let holder = &self.icons[index];
        if stamp != Some(holder.process) {
            if matches!(key, LiveIconKey::Guid(_)) {
                return Err(Refusal::Binding);
            }
            // The owner window is another process's now: the icon is a ghost.
            if facts.owner_of(holder.owner) != Some(holder.process) {
                self.icons.remove(index);
                self.mark(Some(Change::Structure));
            }
            return Err(Refusal::Unknown);
        }
        match message.command {
            TrayCommand::Modify => {
                let filled = fill(&mut self.icons[index], message, &mut self.serials, copy_picture);
                self.mark(filled);
                self.cap_balloons();
            }
            TrayCommand::Delete => {
                self.icons.remove(index);
                self.mark(Some(Change::Structure));
            }
            TrayCommand::SetVersion => {
                let version = message.version.unwrap_or(0);
                if std::mem::replace(&mut self.icons[index].version, version) != version {
                    self.mark(Some(Change::Structure));
                }
            }
            TrayCommand::SetFocus => {
                self.serials += 1;
                self.icons[index].focus_asked = self.serials;
                self.mark(Some(Change::Structure));
            }
            TrayCommand::Add => {}
        }
        Ok(())
    }

    fn position(&self, key: LiveIconKey) -> Option<usize> {
        self.icons.iter().position(|icon| icon.key == key)
    }

    fn prune_where(&mut self, facts: &dyn TrayFacts, scope: impl Fn(&LiveIcon<P>) -> bool) -> bool {
        let before = self.icons.len();
        self.icons.retain(|icon| !scope(icon) || facts.owner_of(icon.owner) == Some(icon.process));
        let pruned = self.icons.len() != before;
        if pruned {
            self.mark(Some(Change::Structure));
        }
        pruned
    }

    /// Keep the newest balloons only.
    fn cap_balloons(&mut self) {
        loop {
            let with_balloon = self.icons.iter().filter(|icon| icon.balloon.is_some());
            if with_balloon.count() <= MOST_BALLOONS {
                return;
            }
            let oldest = self
                .icons
                .iter_mut()
                .filter(|icon| icon.balloon.is_some())
                .min_by_key(|icon| icon.balloon.as_ref().map_or(u64::MAX, |balloon| balloon.serial));
            if let Some(icon) = oldest {
                icon.balloon = None;
            }
            self.tally.note(Refusal::Flood);
        }
    }

    fn mark(&mut self, change: Option<Change>) {
        self.change = self.change.max(change);
    }
}
