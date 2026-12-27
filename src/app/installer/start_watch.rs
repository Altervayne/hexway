//! Watching the Hexway an update opened until it proved that it runs.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::steps::Opening;
use super::work::WorkLink;
use crate::platform::{StartSeen, see_start};

/// The longest a Hexway just opened is watched: past it, Explorer is slow
/// rather than the version broken.
const START_LIMIT: Duration = Duration::from_secs(60);

/// How long a Hexway runs after its mark before its start counts: its workers
/// start and its bars paint after the mark, and a version can still end there.
pub(super) const PROVEN_AFTER: Duration = Duration::from_secs(10);

/// How often the watch looks again.
const START_SLICE: Duration = Duration::from_millis(250);

/// Watch the process `opened` until it has run a while past its start, or
/// ended, at most `START_LIMIT` for the start, or until the window closes. A
/// stop asked before is no reason to look away: the install stands.
pub(super) fn wait_for_start(opened: Option<u32>, link: &WorkLink) -> Opening {
    let look = || opened.map_or(StartSeen::Starting, see_start);
    watch(look, || link.closed(), std::thread::sleep)
}

fn watch(look: impl Fn() -> StartSeen, closed: impl Fn() -> bool, pause: impl Fn(Duration)) -> Opening {
    let (mut waited, mut ran) = (Duration::ZERO, Duration::ZERO);
    loop {
        match look() {
            StartSeen::Ended => return Opening::Ended,
            StartSeen::Started if ran >= PROVEN_AFTER => return Opening::Started,
            StartSeen::Started => ran += START_SLICE,
            StartSeen::Starting if waited >= START_LIMIT => return Opening::StillStarting,
            StartSeen::Starting => {
                ran = Duration::ZERO;
                waited += START_SLICE;
            }
        }
        if closed() {
            return Opening::StillStarting;
        }
        pause(START_SLICE);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Opening, StartSeen, watch};
    use std::cell::Cell;
    use std::time::Duration;

    #[test]
    fn the_watch_ends_a_while_past_the_mark_on_the_end_or_after_a_minute() {
        let looks = Cell::new(0);
        let after = |count: u32, then: StartSeen| {
            looks.set(0);
            let look = || {
                looks.set(looks.get() + 1);
                if looks.get() > count { then } else { StartSeen::Starting }
            };
            let waited = Cell::new(Duration::ZERO);
            (watch(look, || false, |slice| waited.set(waited.get() + slice)), waited.get())
        };
        assert_eq!(after(4, StartSeen::Started), (Opening::Started, Duration::from_secs(11)), "ten more once it says so");
        assert_eq!(after(4, StartSeen::Ended), (Opening::Ended, Duration::from_secs(1)));
        assert_eq!(after(u32::MAX, StartSeen::Ended), (Opening::StillStarting, Duration::from_secs(60)));
        let (marked, soon) = (Cell::new(0), StartSeen::Started);
        let dies = || {
            marked.set(marked.get() + 1);
            if marked.get() > 20 { StartSeen::Ended } else { soon }
        };
        assert_eq!(watch(dies, || false, |_| ()), Opening::Ended, "it ends five seconds after its mark");
        assert_eq!(watch(|| StartSeen::Starting, || true, |_| ()), Opening::StillStarting, "the window closed");
        assert_eq!(watch(|| StartSeen::Started, || true, |_| ()), Opening::StillStarting, "too soon to tell");
    }
}
