//! The overlay pictures of a take of the role, on the UI side: those asked
//! of the imagery worker, those on the device and those that never decode.
//! A picture leaves the device once no overlay of the book shows it, newest
//! or the one before it, and every one of a take's leaves when the role is
//! given back. A thumbnail toolbar's pictures leave once the book holds no
//! toolbar of their change, and at give-back too. One that comes after its take ended is turned away; one the
//! device could not take is asked for again with the next layout.

// -- Crate Imports --
use super::super::imagery_work::{ImageryJob, ImageryWork};
use super::tray_badges::{BadgeSide, previous_overlays};
use crate::platform::BadgeSnapshot;
use crate::render::RenderDevice;

/// How many overlay pictures that never decode are remembered.
const REFUSED_KEPT: usize = 64;

/// Where overlay pictures are kept, and let go of.
pub(in crate::app::state) trait PictureShelf {
    /// Let go of the pictures under `keys`.
    fn drop_pictures(&self, keys: &[u64]);
    /// Forget that the pictures under `keys` never decode.
    fn forget_refusals(&self, keys: &[u64]);
}

impl PictureShelf for RenderDevice {
    fn drop_pictures(&self, keys: &[u64]) {
        self.drop_images(keys);
    }

    fn forget_refusals(&self, keys: &[u64]) {
        self.forget_failed_images_of(keys);
    }
}

impl BadgeSide {
    /// The overlay picture under `key` was answered: whether this take
    /// asked for it.
    fn answered(&mut self, key: u64) -> bool {
        let before = self.asked.len();
        self.asked.retain(|held| *held != key);
        before != self.asked.len()
    }

    /// The overlay picture of `sequence` under `key` is on the device:
    /// whether this take asked for it.
    pub(super) fn arrived(&mut self, key: u64, sequence: u64) -> bool {
        if !self.answered(key) {
            return false;
        }
        if !self.held.iter().any(|(held, _)| *held == key) {
            self.held.push((key, sequence));
        }
        true
    }

    /// The overlay picture under `key` came while the device could not take
    /// it: whether this take asked for it. It is asked for again.
    pub(super) fn not_taken(&mut self, key: u64) -> bool {
        self.answered(key)
    }

    /// The overlay picture under `key` never decodes: whether this take
    /// asked for it. The oldest one remembered past the cap leaves the
    /// `shelf`'s marks too.
    pub(super) fn refuse(&mut self, key: u64, shelf: &impl PictureShelf) -> bool {
        if !self.answered(key) {
            return false;
        }
        if self.refused.len() >= REFUSED_KEPT {
            let oldest = self.refused.remove(0);
            shelf.forget_refusals(&[oldest]);
        }
        self.refused.push(key);
        true
    }

    /// Whether the picture under `key` is not to be asked for: it is
    /// `on_device`, never decodes, or is asked for already.
    pub(super) fn skips(&self, key: u64, on_device: bool) -> bool {
        on_device || self.refused.contains(&key) || self.asked.contains(&key)
    }

    /// Whether `job` is an overlay or toolbar picture no request is out for
    /// any more: one of a take of the role since given back, or of a toolbar
    /// changed since.
    pub(super) fn turns_away(&self, job: &ImageryJob) -> bool {
        match job.work {
            ImageryWork::OverlayPicture { .. } => !self.asked.contains(&job.key),
            ImageryWork::ThumbPicture { .. } => !self.thumb_asked.contains(&job.key),
            _ => false,
        }
    }

    /// Let go of the toolbar pictures on `shelf` of a change no toolbar of
    /// the book shows any more, and of any request still out for them.
    fn let_go_of_old_toolbars(&mut self, shelf: &impl PictureShelf) {
        let shown = |sequence: u64| self.book.thumb_bars.iter().any(|bar| bar.sequence == sequence);
        let (kept, gone): (Vec<_>, Vec<_>) = self.thumb_held.iter().partition(|(_, sequence)| shown(*sequence));
        self.thumb_held = kept;
        let gone: Vec<u64> = gone.into_iter().map(|(key, _)| key).collect();
        self.thumb_asked.retain(|key| !gone.contains(key));
        if !gone.is_empty() {
            shelf.drop_pictures(&gone);
        }
    }

    /// Take `book` as the newest, and let go of the pictures on `shelf` that
    /// no overlay shows any more.
    pub(super) fn take_book(&mut self, book: BadgeSnapshot, shelf: &impl PictureShelf) {
        self.previous = previous_overlays(&self.book, &book, &self.previous);
        self.book = book;
        let shown = |sequence: u64| {
            self.book.records.iter().any(|record| record.overlay.as_ref().is_some_and(|overlay| overlay.sequence == sequence))
                || self.previous.iter().any(|(_, kept)| *kept == sequence)
        };
        let (kept, gone): (Vec<_>, Vec<_>) = self.held.iter().partition(|(_, sequence)| shown(*sequence));
        self.held = kept;
        shelf.drop_pictures(&gone.into_iter().map(|(key, _)| key).collect::<Vec<_>>());
        self.let_go_of_old_toolbars(shelf);
    }

    /// The role was given back: every badge, toolbar and window mark is
    /// forgotten, and `shelf` lets go of every overlay picture of the take
    /// and of its never decoding marks. Returns whether any of them showed.
    pub(super) fn give_back(&mut self, shelf: &impl PictureShelf) -> bool {
        let book = &self.book;
        let had = !(book.records.is_empty() && book.thumb_bars.is_empty() && book.marks.is_empty());
        self.thumb_asked.clear();
        let held: Vec<u64> = self.held.drain(..).chain(self.thumb_held.drain(..)).map(|(key, _)| key).collect();
        shelf.drop_pictures(&held);
        shelf.forget_refusals(&std::mem::take(&mut self.refused));
        self.book = BadgeSnapshot::default();
        self.previous.clear();
        self.asked.clear();
        had
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BadgeSide, PictureShelf};
    use crate::app::state::imagery_work::{ImageryJob, ImageryWork};
    use crate::platform::{BadgeSnapshot, TrayIconCopy};
    use crate::tray::{BadgeRecord, Overlay, ProcessStamp};
    use std::cell::RefCell;
    use std::sync::Arc;

    /// A shelf that writes down what it lets go of.
    #[derive(Default)]
    struct Shelf {
        dropped: RefCell<Vec<u64>>,
        forgotten: RefCell<Vec<u64>>,
    }

    impl PictureShelf for Shelf {
        fn drop_pictures(&self, keys: &[u64]) {
            self.dropped.borrow_mut().extend_from_slice(keys);
        }

        fn forget_refusals(&self, keys: &[u64]) {
            self.forgotten.borrow_mut().extend_from_slice(keys);
        }
    }

    /// A book of no pictures with each window's overlay sequence.
    fn overlays(windows: &[(isize, Option<u64>)]) -> BadgeSnapshot {
        let records = windows
            .iter()
            .map(|(window, sequence)| BadgeRecord {
                window: *window,
                process: ProcessStamp { id: 1, started: 1 },
                overlay: sequence.map(|sequence| Overlay { picture: Arc::new(TrayIconCopy::for_test()), sequence, confirmed: 0, description: None }),
                progress: None,
            })
            .collect();
        BadgeSnapshot { role_epoch: 1, held: true, round: 0, records, ..BadgeSnapshot::default() }
    }

    fn overlay_job(key: u64) -> ImageryJob {
        ImageryJob { key, work: ImageryWork::OverlayPicture { copy: Arc::new(TrayIconCopy::for_test()), pixels: 16, sequence: 1 } }
    }

    #[test]
    fn giving_back_a_book_of_marks_or_toolbars_alone_lays_the_lists_out_again() {
        let shelf = Shelf::default();
        let stamp = crate::tray::ProcessStamp { id: 1, started: 1 };
        let mark = crate::tray::WindowMark { window: 5, process: stamp, asked_off: true, fullscreen: false, asked: 1 };
        let mut side = BadgeSide { book: BadgeSnapshot { marks: vec![mark], ..BadgeSnapshot::default() }, thumb_asked: vec![4], ..BadgeSide::default() };
        assert!(side.give_back(&shelf), "an asked-off window comes back");
        assert!(side.book.marks.is_empty() && side.thumb_asked.is_empty());
        let bar = crate::tray::ThumbBar { window: 5, process: stamp, buttons: Vec::new(), strip: None, sequence: 1 };
        side.book.thumb_bars.push(bar);
        assert!(side.give_back(&shelf));
        assert!(!side.give_back(&shelf), "nothing left");
    }

    /// A book whose one toolbar took the change `sequence`.
    fn toolbar(sequence: u64) -> BadgeSnapshot {
        let bar = crate::tray::ThumbBar { window: 5, process: ProcessStamp { id: 1, started: 1 }, buttons: Vec::new(), strip: None, sequence };
        BadgeSnapshot { thumb_bars: vec![bar], ..BadgeSnapshot::default() }
    }

    fn thumb_job(key: u64) -> ImageryJob {
        ImageryJob { key, work: ImageryWork::ThumbPicture { copy: Arc::new(TrayIconCopy::for_test()), pixels: 16 } }
    }

    #[test]
    fn a_toolbar_s_pictures_leave_once_no_toolbar_shows_their_change_and_all_at_give_back() {
        let shelf = Shelf::default();
        let mut side = BadgeSide { book: toolbar(1), thumb_held: vec![(30, 1), (31, 1)], thumb_asked: vec![31], ..BadgeSide::default() };
        side.take_book(toolbar(1), &shelf);
        assert!(shelf.dropped.borrow().is_empty(), "the same change keeps its pictures");
        assert!(!side.turns_away(&thumb_job(31)), "awaited");
        side.thumb_held.push((40, 2));
        side.take_book(toolbar(2), &shelf);
        assert_eq!(*shelf.dropped.borrow(), [30, 31], "the old change's pictures leave");
        assert_eq!(side.thumb_held, [(40, 2)]);
        assert!(side.thumb_asked.is_empty() && side.turns_away(&thumb_job(31)), "a late one is turned away");
        side.give_back(&shelf);
        assert_eq!(*shelf.dropped.borrow(), [30, 31, 40], "every one at give-back");
        assert!(side.thumb_held.is_empty());
        assert!(!side.turns_away(&ImageryJob { key: 9, work: ImageryWork::Art { bytes: Arc::from(vec![0u8]), pixels: 16 } }), "not a badge's");
    }

    #[test]
    fn only_a_picture_this_take_asked_for_is_held_or_refused() {
        let shelf = Shelf::default();
        let mut side = BadgeSide::default();
        assert!(!side.arrived(7, 1) && !side.refuse(7, &shelf), "never asked");
        side.asked = vec![7, 8];
        assert!(side.arrived(7, 1));
        assert_eq!((side.asked.as_slice(), side.held.as_slice()), ([8].as_slice(), [(7, 1)].as_slice()));
        side.asked.push(7);
        assert!(side.arrived(7, 1));
        assert_eq!(side.held, [(7, 1)], "held once");
        assert!(side.refuse(8, &shelf) && !side.refuse(8, &shelf));
        assert_eq!((side.refused.as_slice(), side.asked.is_empty()), ([8].as_slice(), true));
        assert!(shelf.forgotten.borrow().is_empty());
    }

    #[test]
    fn past_64_refused_pictures_the_oldest_leaves_the_device_s_marks_too() {
        let shelf = Shelf::default();
        let mut side = BadgeSide { asked: (1..=66).collect(), ..BadgeSide::default() };
        for key in 1..=64 {
            assert!(side.refuse(key, &shelf));
        }
        assert!(shelf.forgotten.borrow().is_empty(), "64 are kept");
        assert!(side.refuse(65, &shelf) && side.refuse(66, &shelf));
        assert_eq!(side.refused.len(), 64);
        assert_eq!((side.refused[0], side.refused[63]), (3, 66), "the oldest went");
        assert_eq!(*shelf.forgotten.borrow(), [1, 2]);
    }

    #[test]
    fn a_picture_the_device_could_not_take_is_asked_for_again() {
        let mut side = BadgeSide { asked: vec![7], ..BadgeSide::default() };
        assert!(side.skips(7, false), "asked already");
        assert!(side.not_taken(7));
        assert!(!side.skips(7, false), "asked again");
        assert!(side.held.is_empty(), "not on the device");
        assert!(side.skips(7, true), "unless the device holds it");
        assert!(!side.not_taken(7), "answered once");
        side.refused.push(9);
        assert!(side.skips(9, false), "never decodes");
    }

    #[test]
    fn a_new_book_lets_go_of_the_pictures_no_overlay_shows_any_more() {
        let shelf = Shelf::default();
        let mut side = BadgeSide {
            book: overlays(&[(1, Some(5)), (2, Some(6)), (3, Some(4))]),
            held: vec![(10, 9), (11, 5), (12, 6), (13, 4), (14, 2)],
            ..BadgeSide::default()
        };
        side.take_book(overlays(&[(1, Some(9)), (2, None), (3, Some(4))]), &shelf);
        assert_eq!(side.previous, [(1, 5)]);
        assert_eq!(*shelf.dropped.borrow(), [12, 14]);
        assert_eq!(side.held, [(10, 9), (11, 5), (13, 4)], "the newest and the one before it stay");
        side.take_book(overlays(&[(1, Some(9)), (3, Some(4))]), &shelf);
        assert_eq!(*shelf.dropped.borrow(), [12, 14], "nothing more to let go");
    }

    #[test]
    fn giving_back_lets_go_of_every_picture_and_turns_late_ones_away() {
        let shelf = Shelf::default();
        let mut side = BadgeSide {
            book: overlays(&[(1, Some(9))]),
            overlays_hidden: true,
            previous: vec![(1, 5)],
            asked: vec![20],
            refused: vec![21],
            held: vec![(10, 9), (11, 5)],
            ..BadgeSide::default()
        };
        assert!(!side.turns_away(&overlay_job(20)), "awaited");
        assert!(side.give_back(&shelf), "a badge showed");
        assert_eq!((shelf.dropped.borrow().as_slice(), shelf.forgotten.borrow().as_slice()), ([10, 11].as_slice(), [21].as_slice()));
        assert!(side.book.records.is_empty() && side.previous.is_empty() && side.asked.is_empty());
        assert!(side.held.is_empty() && side.refused.is_empty());
        assert!(side.overlays_hidden, "Windows' switch is read again, not forgotten");
        assert!(side.turns_away(&overlay_job(20)), "a picture asked by the last take is not kept");
        assert!(!side.arrived(20, 3));
        let tray = ImageryWork::TrayPicture { copy: Arc::new(TrayIconCopy::for_test()), pixels: 16, ink: (0, 0, 0), surface: 0.0, icon: 1, serial: 1 };
        assert!(!side.turns_away(&ImageryJob { key: 20, work: tray }), "only overlay pictures are the badges' to turn away");
        assert!(!side.give_back(&shelf), "nothing showed the second time");
    }
}
