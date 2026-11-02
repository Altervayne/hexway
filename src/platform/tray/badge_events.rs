//! The badge book's side of the tray thread: what it keeps beside the book,
//! handing the book to the UI as a whole value behind the tray's own wake,
//! paced on a timer of its own, the asks that the apps send their badges
//! again, and the grace after one. The thumbnail toolbars and the windows'
//! marks go out with the book.

// -- Std Imports --
use std::sync::Arc;

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

// -- Crate Imports --
use super::badge_asks::post_button_created;
use super::tray_facts::{SystemFacts, TrayIconCopy};
use super::tray_thread::{TrayThread, with_thread};
use crate::platform::SystemEvent;
use crate::platform::foreign::tracked_handles;
use crate::tray::{
    BadgeBook, BadgePacer, BadgeRecord, PaceStep, ProcessStamp, Replay, ReplayPlan, ThumbBar, ThumbBars, TrayFacts, WindowMark,
    WindowMarks,
};

/// The tray window's badge timers: the next hand-over, and the end of a
/// re-ask's grace. The tray's own timers use the ids below these.
const BADGE_PUBLISH_TIMER: usize = 6;
const REPLAY_GRACE_TIMER: usize = 7;
/// The most windows remembered for adding thumbnail buttons.
const MOST_THUMB_BAR_WINDOWS: usize = 256;
/// The most windows waiting to be asked for their badges.
pub(super) const MOST_ASKS: usize = 64;

/// The badge book as handed to the UI.
#[derive(Clone, Debug, Default)]
pub(crate) struct BadgeSnapshot {
    /// The take of the role it belongs to.
    pub(crate) role_epoch: u64,
    /// Whether the tray thread still holds the role.
    pub(crate) held: bool,
    /// The round of asks the apps answer: a new one means what comes next
    /// is sent again, not new.
    pub(crate) round: u32,
    pub(crate) records: Vec<BadgeRecord<Arc<TrayIconCopy>>>,
    /// The thumbnail toolbars, and the windows asked off the taskbar or
    /// marked fullscreen.
    pub(crate) thumb_bars: Vec<ThumbBar<Arc<TrayIconCopy>>>,
    pub(crate) marks: Vec<WindowMark>,
}

/// What the tray thread keeps for badges.
#[derive(Default)]
pub(super) struct BadgeDesk {
    pub(super) book: BadgeBook<Arc<TrayIconCopy>>,
    pub(super) pacer: BadgePacer,
    pub(super) replay: ReplayPlan,
    /// The tray window names itself to the taskbar list: badges reach it.
    pub(super) on: bool,
    /// The windows that added thumbnail buttons while the role was held.
    pub(super) thumb_bar: Vec<isize>,
    pub(super) thumbs: ThumbBars<Arc<TrayIconCopy>>,
    pub(super) marks: WindowMarks,
}

impl BadgeDesk {
    pub(super) fn new(on: bool) -> BadgeDesk {
        BadgeDesk { on, ..BadgeDesk::default() }
    }

    pub(super) fn note_thumb_bar(&mut self, window: isize) {
        if !self.thumb_bar.contains(&window) && self.thumb_bar.len() < MOST_THUMB_BAR_WINDOWS {
            self.thumb_bar.push(window);
        }
    }
}

/// Add `windows` to the waiting `asks`, each once, up to `MOST_ASKS`; returns
/// how many were dropped past the cap. A window already waiting is no drop.
pub(super) fn queue_asks(asks: &mut Vec<isize>, windows: &[isize]) -> usize {
    let mut dropped = 0;
    for window in windows {
        if asks.contains(window) {
            continue;
        }
        if asks.len() < MOST_ASKS {
            asks.push(*window);
        } else {
            dropped += 1;
        }
    }
    dropped
}

/// Remove what belongs to a window that is gone or of another process now
/// (`owner_of`): its badges, its thumbnail toolbar and its marks. A hidden
/// window is still a window and keeps them.
fn prune_gone(desk: &mut BadgeDesk, owner_of: &dyn Fn(isize) -> Option<ProcessStamp>) {
    desk.book.prune(owner_of);
    desk.thumbs.prune(owner_of);
    desk.marks.prune(owner_of);
}

/// Begin the round a re-ask opens in `book` at `now`. A first ask keeps
/// nothing, so it only begins the round; an ask again prunes the windows
/// gone first, then keeps the rest for the grace, whose length it returns.
fn begin_round_for<P: Clone>(
    book: &mut BadgeBook<P>,
    replay: Replay,
    now: u64,
    owner_of: &dyn Fn(isize) -> Option<ProcessStamp>,
) -> Option<u64> {
    if replay == Replay::Ask {
        book.begin_round();
        return None;
    }
    book.prune(owner_of);
    Some(book.begin_replay(now))
}

/// The process a window belongs to, stamped, while it is a window.
pub(super) fn badge_owner(window: isize) -> Option<ProcessStamp> {
    SystemFacts::default().owner_of(window as u32)
}

/// One of the badge timers fired: returns whether `id` was one. Each is one
/// shot.
pub(super) fn badge_timer_fired(id: usize) -> bool {
    if id != BADGE_PUBLISH_TIMER && id != REPLAY_GRACE_TIMER {
        return false;
    }
    if let Some(tray) = with_thread(|state| state.windows.tray) {
        // SAFETY: a timer of this thread's own window.
        unsafe {
            let _ = KillTimer(Some(tray), id);
        }
    }
    if id == BADGE_PUBLISH_TIMER {
        pace_badges(with_thread(|state| state.badges.pacer.step(state.now())).unwrap_or(PaceStep::Idle));
        return true;
    }
    let ended = with_thread(|state| {
        let now = state.now();
        let left = state.badges.book.end_replay(now);
        let step = state.badges.book.take_change().map(|change| state.badges.pacer.note(change, now));
        (left, step)
    });
    let (left, step) = ended.unwrap_or_default();
    if let Some(left) = left {
        arm(REPLAY_GRACE_TIMER, left);
    }
    pace_badges(step.unwrap_or(PaceStep::Idle));
    true
}

/// Hand the book over now, or arm the timer for when it may go.
pub(super) fn pace_badges(step: PaceStep) {
    match step {
        PaceStep::Publish => {
            with_thread(publish_badges);
        }
        PaceStep::WaitFor(milliseconds) => arm(BADGE_PUBLISH_TIMER, milliseconds),
        PaceStep::Idle => {}
    }
}

/// Hand the whole book to the UI and wake it; its refusals join the tray's.
pub(super) fn publish_badges(state: &mut TrayThread) {
    prune_gone(&mut state.badges, &badge_owner);
    let _ = state.badges.book.take_change();
    let snapshot = BadgeSnapshot {
        role_epoch: state.shared.role_epoch,
        held: state.role.holds(),
        round: state.badges.book.round(),
        records: state.badges.book.records().to_vec(),
        thumb_bars: state.badges.thumbs.bars().to_vec(),
        marks: state.badges.marks.marks().to_vec(),
    };
    if let Ok(mut slot) = state.shared.badges.lock() {
        *slot = Some(snapshot);
    }
    if let Err(error) = state.poster.post_signal(SystemEvent::TrayChanged) {
        eprintln!("hexway: the tray could not wake the bar: {error}");
    }
    state.unsaid.absorb(state.badges.book.take_tally());
}

/// Ask every tracked window to send its badges again, Hexway's tray being
/// first; `Replay::Again` keeps the book's badges through the grace first.
/// Either way a new round begins, and the book goes out at once, so the bar
/// takes the answers as sent again.
pub(super) fn replay_badges(replay: Replay) {
    let asked = with_thread(|state| {
        if !state.badges.on {
            return None;
        }
        let now = state.now();
        let grace = begin_round_for(&mut state.badges.book, replay, now, &badge_owner);
        let step = state.badges.book.take_change().map(|change| state.badges.pacer.note(change, now));
        Some((grace, step))
    });
    let Some((grace, step)) = asked.flatten() else {
        return;
    };
    if let Some(milliseconds) = grace {
        arm(REPLAY_GRACE_TIMER, milliseconds);
    }
    pace_badges(step.unwrap_or(PaceStep::Idle));
    post_button_created(&tracked_handles(), "take");
}

/// Arm the badge timer `id` on this thread's tray window.
fn arm(id: usize, milliseconds: u64) {
    if let Some(tray) = with_thread(|state| state.windows.tray) {
        // SAFETY: a timer on this thread's own window.
        unsafe { SetTimer(Some(tray), id, milliseconds.clamp(1, 60_000) as u32, None) };
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BadgeDesk, MOST_ASKS, begin_round_for, prune_gone, queue_asks};
    use crate::tray::{BadgeBook, BadgeMessage, MarkRequest, ProcessStamp, REPLAY_GRACE, Replay};

    const STAMP: ProcessStamp = ProcessStamp { id: 10, started: 5 };

    fn present(_: isize) -> Option<ProcessStamp> {
        Some(STAMP)
    }

    fn gone(_: isize) -> Option<ProcessStamp> {
        None
    }

    fn progress(window: isize) -> BadgeMessage {
        BadgeMessage::ProgressValue { window, value: 10 }
    }

    #[test]
    fn the_sixty_fifth_ask_is_dropped_and_counted_and_a_window_already_waiting_is_no_drop() {
        let first: Vec<isize> = (1..=64).collect();
        let mut asks = Vec::new();
        assert_eq!(queue_asks(&mut asks, &first), 0);
        assert_eq!(asks.len(), MOST_ASKS);
        assert_eq!(queue_asks(&mut asks, &[65]), 1, "the 65th");
        assert_eq!(queue_asks(&mut asks, &[3, 65, 66]), 2, "a waiting window is no drop; the others are");
        assert_eq!(asks, first, "nothing past the cap was kept");
        asks.truncate(3);
        assert_eq!(queue_asks(&mut asks, &[65]), 0, "room again");
        assert_eq!(asks, [1, 2, 3, 65]);
    }

    #[test]
    fn publishing_prunes_the_badges_toolbars_and_marks_of_windows_gone_and_keeps_the_rest() {
        let mut desk = BadgeDesk::new(true);
        desk.book.receive(progress(7), &present, &mut |_| None).expect("taken");
        desk.thumbs.add(7, &[], &present, &mut |_| None).expect("added");
        desk.marks.note(7, MarkRequest::Fullscreen(true), &present).expect("noted");
        prune_gone(&mut desk, &present);
        assert_eq!((desk.book.records().len(), desk.thumbs.bars().len(), desk.marks.marks().len()), (1, 1, 1));
        prune_gone(&mut desk, &gone);
        assert_eq!((desk.book.records().len(), desk.thumbs.bars().len(), desk.marks.marks().len()), (0, 0, 0));
    }

    #[test]
    fn an_ask_again_prunes_the_windows_gone_before_the_grace_and_a_first_ask_keeps_nothing_to_prune() {
        let mut book = BadgeBook::<u32>::default();
        book.receive(progress(7), &present, &mut |_| None).expect("taken");
        assert_eq!(begin_round_for(&mut book, Replay::Again, 100, &gone), Some(REPLAY_GRACE));
        assert!(book.records().is_empty(), "the window that went is pruned");
        assert_eq!(book.round(), 1);
        let mut first = BadgeBook::<u32>::default();
        first.receive(progress(7), &present, &mut |_| None).expect("taken");
        assert_eq!(begin_round_for(&mut first, Replay::Ask, 100, &gone), None, "no grace");
        assert_eq!(first.round(), 1, "the round began");
        assert_eq!(first.records().len(), 1, "the first ask prunes nothing");
    }
}
