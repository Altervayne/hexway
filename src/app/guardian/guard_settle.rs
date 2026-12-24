//! What a guardian does with the hold its Hexway ended with. Left alone, it
//! settles it and looks again while Explorer is busy, for as long as an hour:
//! a Hexway that quit with Explorer frozen left the taskbar to it. A setup or the
//! uninstaller that asked it to quit waits for it `QUIT_LIMIT` at most and
//! settles the record itself next: such a guardian settles once when that
//! still fits, and never looks again; when it does not fit, it only shows
//! the taskbar, which waits on nothing, so no taskbar is left hidden if the
//! asker ends before it settles. Pure, over hands a test can fake.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::guard_judge::{GuardEvent, GuardStep, RecordView, judge, record_view};
use crate::app::quit_bound::QUIT_LIMIT;
use crate::app::takeover::{SETTLE_BOUND, SETTLE_LOOK_EVERY, SETTLE_WAIT, Settled, ShellHands, settle, settle_again_within};
use crate::config::{LastEnd, RecordRead};
use crate::platform::TASKBAR_CALL_BOUND;

/// What the guardian keeps of the asker's wait for its own end: files, the
/// windows shown, the process ending.
const ASK_MARGIN: Duration = Duration::from_secs(1);
/// How long after a request a settle may still begin.
const SETTLE_ROOM: Duration = QUIT_LIMIT.saturating_sub(ASK_MARGIN).saturating_sub(SETTLE_BOUND);

/// The looks of a guardian at an Explorer that does not answer, one a second.
pub(super) const GUARD_LOOKS: usize = 3600;

/// The most a guardian still does when a request comes just after it looked
/// for one: a settle, or the wait and the read of one look, or the wait for
/// the lock.
const LONGEST_AFTER_ASK: Duration = longest(SETTLE_BOUND, longest(SETTLE_LOOK_EVERY.saturating_add(TASKBAR_CALL_BOUND), SETTLE_WAIT));

const _: () = assert!(LONGEST_AFTER_ASK.saturating_add(ASK_MARGIN).as_millis() <= QUIT_LIMIT.as_millis());
const _: () = assert!(!SETTLE_ROOM.is_zero(), "a settle fits after a request");

const fn longest(one: Duration, other: Duration) -> Duration {
    if one.as_nanos() > other.as_nanos() { one } else { other }
}

/// The hold a guardian answers for: its Hexway, by id and start time, and
/// how that ended.
#[derive(Clone, Copy, Debug)]
pub(super) struct OwnHold {
    pub(super) owner: (u32, u64),
    pub(super) end: LastEnd,
}

/// What became of the hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HoldEnd {
    /// The record no longer holds it.
    Gone,
    Settled(Settled),
    /// The taskbar was shown, the rest left to whoever asked.
    Left,
    /// Another process held the settle lock past the wait.
    LockHeld,
}

/// Whether whoever made a request `asked_ago` still waits for the guardian.
fn asker_waits(asked_ago: Option<Duration>) -> bool {
    asked_ago.is_some_and(|ago| ago < QUIT_LIMIT)
}

/// How long a settle may wait for the lock, a request made `asked_ago`;
/// `None` when it would no longer end within the asker's wait.
fn lock_wait(asked_ago: Option<Duration>) -> Option<Duration> {
    match asked_ago.filter(|_| asker_waits(asked_ago)) {
        Some(ago) => SETTLE_ROOM.checked_sub(ago),
        None => Some(SETTLE_WAIT),
    }
}

/// End `hold`, its Hexway gone: `read` reads the record, `lock` waits so long
/// at most for the settle lock, taken afresh for each settle so nobody waits
/// out the looks, and `asked` tells how long ago a request to quit was made.
pub(super) fn end_hold<Hands: ShellHands, Lock>(
    hands: &mut Hands,
    hold: OwnHold,
    read: impl Fn(&mut Hands) -> RecordRead,
    asked: impl Fn() -> Option<Duration>,
    mut lock: impl FnMut(Duration) -> Option<Lock>,
    runs: impl Fn(u32, u64) -> bool,
) -> HoldEnd {
    let Some(first) = lock_wait(asked()).and_then(&mut lock) else {
        return if asker_waits(asked()) { leave(hands, hold, read) } else { HoldEnd::LockHeld };
    };
    // Asked during the wait for the lock.
    if lock_wait(asked()).is_none() {
        return leave(hands, hold, read);
    }
    let settle_own = |hands: &mut Hands| {
        let found = read(hands);
        match record_view(&found, hold.owner) {
            RecordView::Mine => settle(hands, &found, hold.end, &runs),
            RecordView::Others => Settled::HolderRuns,
            RecordView::Free => Settled::Nothing,
        }
    };
    let settled = settle_own(hands);
    drop(first);
    if matches!(settled, Settled::Nothing | Settled::HolderRuns) {
        return HoldEnd::Gone;
    }
    HoldEnd::Settled(settle_again_within(GUARD_LOOKS, hands, settled, || asker_waits(asked()), |hands| match lock(Duration::ZERO) {
        Some(_lock) => settle_own(hands),
        None => Settled::LockHeld,
    }))
}

/// Leave `hold` to whoever asked, its taskbar shown while the record still
/// names it; another Hexway's is not touched.
fn leave<Hands: ShellHands>(hands: &mut Hands, hold: OwnHold, read: impl Fn(&mut Hands) -> RecordRead) -> HoldEnd {
    if judge(GuardEvent::HexwayEnded, record_view(&read(hands), hold.owner)) != GuardStep::Settle {
        return HoldEnd::Gone;
    }
    hands.show_taskbars();
    HoldEnd::Left
}
