//! Looking at the hold while Hexway may hold the Windows taskbar, each
//! second, on each layout pass and at each look at the bands: a hold the
//! restore guard already gave back is the app's to follow, and while one
//! stands, every window of the held Explorer's taskbar that shows is hidden
//! by level, heard showing or not, since Explorer can show one with no show
//! event, during a take or later. Only that Explorer's windows: a restarted
//! Explorer's wait until its auto-hide is set back. And the app's own
//! give-back, which takes the hold out before anything shows, so no look
//! hides what it shows.

// -- Crate Imports --
use super::restore_guard::HeldSlot;
use super::trial::TakeoverPhase;
use super::way_back::{GiveBack, ShellHands, WayBack, give_back, original_of};

/// What a look at the hold found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum HoldLook {
    /// Hexway holds no taskbar.
    Beside,
    /// The phase holds, but the restore guard already gave the hold back:
    /// the app follows.
    GivenBack,
    /// The hold stands; `hidden` windows were found shown and hidden.
    Held { hidden: usize },
}

/// Look at the hold in `held` while the takeover is at `phase`, `by` naming
/// the look: while it stands, hide the windows of the taskbar of `explorer`,
/// the Explorer process whose taskbar the take or the last restart hid, that
/// show. Every give-back takes the hold out first, so none is fought; the
/// one a refused take makes runs with the hold still in, and is safe because
/// the phase is still beside then.
pub(in crate::app) fn look_at_hold(
    hands: &mut impl ShellHands,
    phase: TakeoverPhase,
    held: &HeldSlot,
    explorer: Option<u32>,
    by: &'static str,
) -> HoldLook {
    if !phase.holds() {
        return HoldLook::Beside;
    }
    if !held.holds() {
        return HoldLook::GivenBack;
    }
    let hidden = explorer.map_or(0, |explorer| hands.hide_shown_taskbars(explorer, by));
    HoldLook::Held { hidden }
}

/// Whether the app follows a wake of the restore guard's: the phase holds
/// and `held` no longer does. A wake with no hold, or one after the app's
/// own give-back, which ended the phase, follows nothing.
pub(in crate::app) fn follows_given_back(phase: TakeoverPhase, held: &HeldSlot) -> bool {
    phase.holds() && !held.holds()
}

/// Give the Windows taskbar back as `way` on the app's side, the phase
/// holding when `phase_holds`: the hold comes out of `held` before anything
/// shows, and the show watch stops; `live` reads auto-hide once it is out.
/// When the restore guard already gave the hold back, the taskbar is shown
/// once more, since a look's hide asked just before the guard's show can land
/// after it, and the tray is let go. `None` when nothing was held.
pub(in crate::app) fn bring_back(
    hands: &mut impl ShellHands,
    held: &HeldSlot,
    phase_holds: bool,
    live: impl FnOnce() -> Option<u32>,
    way: WayBack,
) -> Option<GiveBack> {
    let taken = held.take();
    if taken.is_none() && !phase_holds {
        return None;
    }
    hands.stop_watching_shows();
    Some(match taken {
        Some(taken) => give_back(hands, Some(original_of(&taken.hold, live())), way.last_end()),
        None => {
            hands.show_taskbars();
            hands.give_back_tray();
            GiveBack { put_back: true, recorded: true }
        }
    })
}
