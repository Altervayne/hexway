//! The exits under way, each by its surface and when its fade ends, and the
//! windows that are destroyed rather than hidden (notice chips, balloon
//! banners, a quick ring), each held by its serial until its fade has run.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::SurfaceId;
use super::super::ring::RingWindow;
use super::super::screens::NoticeWindow;
use super::super::tray::BannerWindow;

/// Windows on their way out, each by its serial, held until their fade has
/// run; letting one go destroys it.
pub(in crate::app::state) struct Departing<Held> {
    windows: Vec<(u64, Held)>,
}

impl<Held> Default for Departing<Held> {
    fn default() -> Self {
        Departing { windows: Vec::new() }
    }
}

impl<Held> Departing<Held> {
    /// Hold `window` as `serial` while it fades.
    pub(in crate::app::state) fn hold(&mut self, serial: u64, window: Held) {
        self.windows.push((serial, window));
    }

    pub(in crate::app::state) fn get(&self, serial: u64) -> Option<&Held> {
        self.windows.iter().find(|(held, _)| *held == serial).map(|(_, window)| window)
    }

    pub(in crate::app::state) fn get_mut(&mut self, serial: u64) -> Option<&mut Held> {
        self.windows.iter_mut().find(|(held, _)| *held == serial).map(|(_, window)| window)
    }

    /// The serial of the window `wanted` holds for.
    pub(in crate::app::state) fn find(&self, wanted: impl Fn(&Held) -> bool) -> Option<u64> {
        self.windows.iter().find(|(_, window)| wanted(window)).map(|(serial, _)| *serial)
    }

    /// Let `serial` go: it is handed back to be destroyed.
    pub(in crate::app::state) fn release(&mut self, serial: u64) -> Option<Held> {
        let index = self.windows.iter().position(|(held, _)| *held == serial)?;
        Some(self.windows.remove(index).1)
    }
}

/// The exits under way, and when each ends, with the windows that leave
/// for good.
pub(in crate::app::state) struct ExitBook<Notice = NoticeWindow, Banner = BannerWindow, Ring = RingWindow> {
    exits: Vec<(SurfaceId, Instant)>,
    /// Notice chips, balloon banners and quick rings, fading before they are
    /// destroyed.
    pub(in crate::app::state) notices: Departing<Notice>,
    pub(in crate::app::state) banners: Departing<Banner>,
    pub(in crate::app::state) rings: Departing<Ring>,
    serial: u64,
}

impl<Notice, Banner, Ring> Default for ExitBook<Notice, Banner, Ring> {
    fn default() -> Self {
        ExitBook {
            exits: Vec::new(),
            notices: Departing::default(),
            banners: Departing::default(),
            rings: Departing::default(),
            serial: 0,
        }
    }
}

/// A window an ended exit lets go of, to be destroyed.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::app::state) enum Released<Notice, Banner, Ring> {
    Notice(Notice),
    Banner(Banner),
    Ring(Ring),
}

impl<Notice, Banner, Ring> ExitBook<Notice, Banner, Ring> {
    /// Book `id`'s exit to end at `due`, in place of one it had.
    pub(in crate::app::state) fn begin(&mut self, id: SurfaceId, due: Instant) {
        self.cancel(id);
        self.exits.push((id, due));
    }

    /// Drop `id`'s exit. Returns whether it had one.
    pub(in crate::app::state) fn cancel(&mut self, id: SurfaceId) -> bool {
        let before = self.exits.len();
        self.exits.retain(|(booked, _)| *booked != id);
        self.exits.len() != before
    }

    /// Whether `id` is on its way out.
    pub(in crate::app::state) fn is_leaving(&self, id: SurfaceId) -> bool {
        self.exits.iter().any(|(booked, _)| *booked == id)
    }

    /// The exits ended by `now`, taken from the book.
    pub(in crate::app::state) fn due(&mut self, now: Instant) -> Vec<SurfaceId> {
        let ended: Vec<SurfaceId> = self.exits.iter().filter(|(_, due)| *due <= now).map(|(id, _)| *id).collect();
        self.exits.retain(|(_, due)| *due > now);
        ended
    }

    /// How long after `now` the next exit ends, while one is under way.
    pub(in crate::app::state) fn next_wake(&self, now: Instant) -> Option<Duration> {
        self.exits.iter().map(|(_, due)| due.saturating_duration_since(now)).min()
    }

    /// Every exit under way, taken from the book to end at once.
    pub(in crate::app::state) fn take_all(&mut self) -> Vec<SurfaceId> {
        std::mem::take(&mut self.exits).into_iter().map(|(id, _)| id).collect()
    }

    /// End `id`'s exit in the book: its booking goes, and the notice chip,
    /// banner or ring held for it is handed back to be destroyed, once.
    pub(in crate::app::state) fn finish(&mut self, id: SurfaceId) -> Option<Released<Notice, Banner, Ring>> {
        self.cancel(id);
        match id {
            SurfaceId::Notice(serial) => self.notices.release(serial).map(Released::Notice),
            SurfaceId::Balloon(serial) => self.banners.release(serial).map(Released::Banner),
            SurfaceId::Ring(serial) => self.rings.release(serial).map(Released::Ring),
            _ => None,
        }
    }

    /// A serial no window leaving had before.
    pub(in crate::app::state) fn next_serial(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Departing, ExitBook, Released};
    use crate::app::state::surface_exit::SurfaceId;
    use std::time::{Duration, Instant};

    fn book() -> ExitBook<&'static str, &'static str, &'static str> {
        ExitBook::default()
    }

    #[test]
    fn the_book_wakes_for_the_earliest_exit_and_hands_back_each_one_due() {
        let now = Instant::now();
        let later = |milliseconds| now + Duration::from_millis(milliseconds);
        let mut book = book();
        assert_eq!(book.next_wake(now), None, "no exit, no wake");
        book.begin(SurfaceId::Start, later(120));
        book.begin(SurfaceId::Flyout, later(83));
        book.begin(SurfaceId::Submenu, later(83));
        assert_eq!(book.next_wake(now), Some(Duration::from_millis(83)), "the earliest");
        assert!(book.is_leaving(SurfaceId::Flyout) && !book.is_leaving(SurfaceId::Status));
        assert_eq!(book.due(later(90)), [SurfaceId::Flyout, SurfaceId::Submenu], "a submenu leaves with its menu");
        assert!(book.is_leaving(SurfaceId::Start) && !book.is_leaving(SurfaceId::Flyout));
        book.begin(SurfaceId::Start, later(200));
        assert!(book.due(later(150)).is_empty(), "a second exit replaces the first, still fading");
        assert_eq!(book.due(later(200)), [SurfaceId::Start]);
        assert_eq!((book.next_wake(now), book.is_leaving(SurfaceId::Start)), (None, false), "taken once");
        book.begin(SurfaceId::Status, later(120));
        assert!(book.cancel(SurfaceId::Status) && !book.cancel(SurfaceId::Status), "a reopen cancels it once");
        assert!(book.due(later(1000)).is_empty());
    }

    #[test]
    fn several_chips_leave_at_once_each_on_its_own_wake() {
        let now = Instant::now();
        let later = |milliseconds| now + Duration::from_millis(milliseconds);
        let mut book = book();
        let (first, second) = (book.next_serial(), book.next_serial());
        assert_ne!(first, second, "each window leaving has its own serial");
        book.begin(SurfaceId::Notice(first), later(120));
        book.begin(SurfaceId::Balloon(second), later(150));
        book.begin(SurfaceId::RunChip, later(60));
        assert_eq!(book.next_wake(now), Some(Duration::from_millis(60)));
        assert_eq!(book.due(later(60)), [SurfaceId::RunChip]);
        assert_eq!(book.next_wake(later(60)), Some(Duration::from_millis(60)), "the notice next");
        assert_eq!(book.due(later(120)), [SurfaceId::Notice(first)]);
        assert_eq!(book.due(later(150)), [SurfaceId::Balloon(second)]);
    }

    #[test]
    fn a_window_leaving_for_good_is_held_until_its_fade_has_run_then_let_go() {
        let mut departing = Departing::default();
        departing.hold(1, "update notice");
        departing.hold(2, "balloon");
        assert_eq!(departing.get_mut(1).copied(), Some("update notice"), "still showing its fade");
        assert_eq!((departing.find(|held| *held == "balloon"), departing.find(|_| false)), (Some(2), None));
        assert_eq!(departing.release(1), Some("update notice"), "destroyed once its exit ends");
        assert_eq!(departing.release(1), None, "let go once");
        assert_eq!(departing.get(2).copied(), Some("balloon"), "the other still fades");
        assert_eq!(departing.release(2), Some("balloon"));
    }

    #[test]
    fn ending_every_exit_at_once_takes_them_all_from_the_book() {
        let now = Instant::now();
        let mut book = book();
        book.begin(SurfaceId::Notice(1), now + Duration::from_millis(120));
        book.begin(SurfaceId::Balloon(2), now + Duration::from_millis(120));
        book.begin(SurfaceId::Status, now + Duration::from_millis(120));
        assert_eq!(book.take_all(), [SurfaceId::Notice(1), SurfaceId::Balloon(2), SurfaceId::Status]);
        assert_eq!((book.is_leaving(SurfaceId::Status), book.next_wake(now)), (false, None), "nothing left to wake for");
    }

    #[test]
    fn an_ended_exit_lets_its_window_go_once_whether_due_or_ended_at_once() {
        let now = Instant::now();
        let mut book = book();
        let (notice, banner) = (book.next_serial(), book.next_serial());
        book.notices.hold(notice, "update notice");
        book.banners.hold(banner, "balloon");
        book.begin(SurfaceId::Notice(notice), now + Duration::from_millis(120));
        book.begin(SurfaceId::Balloon(banner), now + Duration::from_millis(500));
        book.begin(SurfaceId::Status, now + Duration::from_millis(120));
        let due: Vec<_> = book.due(now + Duration::from_millis(120)).into_iter().map(|id| book.finish(id)).collect();
        assert_eq!(due, [Some(Released::Notice("update notice")), None], "the notice goes, the status window hides");
        assert_eq!(book.finish(SurfaceId::Notice(notice)), None, "let go once");
        assert_eq!(book.notices.get(notice), None, "nothing left held");
        let ended: Vec<_> = book.take_all().into_iter().map(|id| book.finish(id)).collect();
        assert_eq!(ended, [Some(Released::Banner("balloon"))], "every exit ended at once lets its window go");
        let ring = book.next_serial();
        book.rings.hold(ring, "ring");
        book.begin(SurfaceId::Ring(ring), now + Duration::from_millis(83));
        assert_eq!(book.finish(SurfaceId::Ring(ring)), Some(Released::Ring("ring")), "a ring goes the same way");
        assert_eq!(book.finish(SurfaceId::Balloon(banner)), None);
        book.begin(SurfaceId::RunChip, now + Duration::from_millis(120));
        assert_eq!(book.finish(SurfaceId::RunChip), None, "a chip that hides holds nothing");
        assert!(!book.is_leaving(SurfaceId::RunChip), "and its booking goes with it");
    }
}
