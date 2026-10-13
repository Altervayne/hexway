//! Holding the tray role. The role is a lease, not a deed: the tray apps
//! talk to is whichever `Shell_TrayWnd` comes first, and Explorer puts its
//! own back above Hexway's when its taskbar is clicked, hidden, shown or
//! told a new auto-hide state. So the take, the retake, every change of the
//! foreground window and every change the app makes to Explorer's taskbar
//! look again, and look once more 100 ms and 600 ms later, since Explorer's
//! reordering lands after the change; when Explorer's is first, Hexway's is
//! raised again, so the raise is the last word. When Explorer's own tray
//! window goes or is replaced, Explorer is restarting, and raising Hexway's
//! then leaves Explorer's taskbar undrawn for good: the hold stands aside,
//! raises nothing, waits for Explorer's own `TaskbarCreated`, then takes the
//! role again 4 s later and tells the apps to add their icons again. A
//! broadcast that never comes ends the wait after 15 s once Explorer's tray
//! window is there. Explorer also raises its tray window on its own, with
//! no foreground change, when another app's appbar moves: every z-order
//! change Explorer makes looks again too, at most once per 100 ms. A message
//! about an icon the tray never heard added means Explorer's window was
//! first when the app added it, so the apps are asked to add their icons
//! again, at most once per 30 s; an app's add of an icon Hexway holds
//! replaces it in place. The machine is pure: the tray thread looks, feeds
//! what it saw at what time, and does what comes back.

/// When the two looks after a foreground change come, and how long after
/// Explorer's `TaskbarCreated` the role is taken again, in milliseconds.
pub(crate) const FIRST_RECHECK: u64 = 100;
pub(crate) const SECOND_RECHECK: u64 = 600;
pub(crate) const RETAKE_DELAY: u64 = 4000;
/// How long the hold stands aside for a `TaskbarCreated` that never comes.
pub(crate) const STAND_ASIDE_LIMIT: u64 = 15_000;
/// The least time between two looks a reorder asks for, in milliseconds.
pub(crate) const REORDER_SPACING: u64 = 100;
/// The least time between two requests that the apps add their icons
/// again after one was missed, in milliseconds.
pub(crate) const REBROADCAST_SPACING: u64 = 30_000;

/// What the tray thread saw of the shell's tray windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TrayLook {
    /// Hexway's tray window is the one apps find first.
    pub(crate) ours_first: bool,
    /// Explorer's own tray window by its handle bits, when it has one.
    pub(crate) explorer: Option<isize>,
}

/// What the tray thread does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RoleAction {
    /// Put Hexway's tray window first.
    Raise,
    /// Broadcast `TaskbarCreated`, so the apps add their icons to Hexway's.
    Broadcast,
    /// Look again after `FIRST_RECHECK` and after `SECOND_RECHECK`.
    ArmRechecks,
    /// Take the role again after this many milliseconds.
    ArmRetake(u64),
}

/// Where the hold stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RoleState {
    /// The role is not Hexway's.
    Released,
    /// Hexway holds the role, beside Explorer's tray window as it was seen.
    Holding { explorer: Option<isize> },
    /// Explorer is restarting since this time, in milliseconds: nothing is
    /// raised until its `TaskbarCreated`, or the limit with its tray there.
    StandingAside { since: u64 },
    /// Explorer's `TaskbarCreated` came: the role is taken again at this
    /// time, in milliseconds.
    Retaking { at: u64 },
}

/// The hold's state machine.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RoleHold {
    state: RoleState,
    /// When a reorder last looked, and when the apps were last asked to add
    /// their icons again after a missed one.
    reorder_looked: Option<u64>,
    rebroadcast: Option<u64>,
}

impl Default for RoleHold {
    fn default() -> RoleHold {
        RoleHold { state: RoleState::Released, reorder_looked: None, rebroadcast: None }
    }
}

impl RoleHold {
    /// Whether the role is Hexway's, standing aside or retaking included.
    pub(crate) fn holds(&self) -> bool {
        self.state != RoleState::Released
    }

    /// Take the role, Explorer's tray window being as `look` saw it.
    pub(crate) fn take(&mut self, look: TrayLook) -> Vec<RoleAction> {
        if self.state != RoleState::Released {
            return Vec::new();
        }
        self.state = RoleState::Holding { explorer: look.explorer };
        vec![RoleAction::Raise, RoleAction::Broadcast, RoleAction::ArmRechecks]
    }

    /// The foreground window changed at `now`, or the app changed Explorer's
    /// taskbar: look now and twice more.
    pub(crate) fn foreground_changed(&mut self, look: TrayLook, now: u64) -> Vec<RoleAction> {
        let mut actions = self.look_again(look, now);
        if matches!(self.state, RoleState::Holding { .. }) {
            actions.push(RoleAction::ArmRechecks);
        }
        actions
    }

    /// Explorer changed the z-order of its windows at `now`. Hexway's own
    /// raises never reach here; a burst of Explorer's looks once per
    /// `REORDER_SPACING`.
    pub(crate) fn reordered(&mut self, look: TrayLook, now: u64) -> Vec<RoleAction> {
        if !matches!(self.state, RoleState::Holding { .. }) {
            return Vec::new();
        }
        if self.reorder_looked.is_some_and(|at| now.saturating_sub(at) < REORDER_SPACING) {
            return Vec::new();
        }
        self.reorder_looked = Some(now);
        self.foreground_changed(look, now)
    }

    /// A message at `now` named an icon the tray never heard added: ask the
    /// apps to add their icons again, unless that was asked lately.
    pub(crate) fn icon_missed(&mut self, now: u64) -> Vec<RoleAction> {
        if !matches!(self.state, RoleState::Holding { .. }) {
            return Vec::new();
        }
        if self.rebroadcast.is_some_and(|at| now.saturating_sub(at) < REBROADCAST_SPACING) {
            return Vec::new();
        }
        self.rebroadcast = Some(now);
        vec![RoleAction::Broadcast]
    }

    /// A look after a change came due at `now`.
    pub(crate) fn recheck(&mut self, look: TrayLook, now: u64) -> Vec<RoleAction> {
        self.look_again(look, now)
    }

    /// A `TaskbarCreated` that Hexway did not broadcast arrived at `now`:
    /// Explorer's, after it restarted.
    pub(crate) fn taskbar_created(&mut self, now: u64) -> Vec<RoleAction> {
        match self.state {
            RoleState::Released => Vec::new(),
            _ => {
                self.state = RoleState::Retaking { at: now + RETAKE_DELAY };
                vec![RoleAction::ArmRetake(RETAKE_DELAY)]
            }
        }
    }

    /// The wait after Explorer's `TaskbarCreated`, or for one that never
    /// came, may have ended at `now`. A wait that has not run its course is
    /// armed again: the timer message can come from anyone. Standing aside
    /// past its limit retakes only once Explorer's tray window is there.
    pub(crate) fn retake_due(&mut self, look: TrayLook, now: u64) -> Vec<RoleAction> {
        let at = match self.state {
            RoleState::Retaking { at } => at,
            RoleState::StandingAside { since } => since + STAND_ASIDE_LIMIT,
            _ => return Vec::new(),
        };
        if now < at {
            return vec![RoleAction::ArmRetake(at - now)];
        }
        if look.explorer.is_none() {
            return vec![RoleAction::ArmRetake(STAND_ASIDE_LIMIT)];
        }
        self.state = RoleState::Holding { explorer: look.explorer };
        vec![RoleAction::Raise, RoleAction::Broadcast, RoleAction::ArmRechecks]
    }

    /// Stop holding: nothing is raised from here on.
    pub(crate) fn give_back(&mut self) {
        self.state = RoleState::Released;
    }

    fn look_again(&mut self, look: TrayLook, now: u64) -> Vec<RoleAction> {
        let RoleState::Holding { explorer } = self.state else {
            return Vec::new();
        };
        if look.explorer != explorer {
            self.state = RoleState::StandingAside { since: now };
            return vec![RoleAction::ArmRetake(STAND_ASIDE_LIMIT)];
        }
        if look.ours_first { Vec::new() } else { vec![RoleAction::Raise] }
    }
}
