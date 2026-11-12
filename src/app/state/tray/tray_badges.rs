//! The badge book on the UI side. Each hand-over from the tray thread is a
//! whole book and replaces the last; a wake with no new book keeps it. A
//! book from an earlier take of the role, or one sent after the tray let go,
//! is dropped, and giving the role back empties the book in the same step as
//! the tray. Windows' badge switch is read here too: off hides overlays when
//! drawn, never progress, and the book keeps every badge either way. A new
//! book lays the window lists out again, and a window whose overlay changed
//! keeps showing the one before until the new one is decoded. What becomes
//! of the overlay pictures is kept in `badge_pictures`. The windows apps
//! asked off the taskbar, or marked fullscreen, are followed before each
//! layout of the lists.

// -- Crate Imports --
use super::super::AppState;
use super::call_view::{CallLedger, give_back_calls};
use crate::app::windows::badge_rules::windows_to_ask;
use crate::app::windows::taskbar_marks::{AskedOffMemory, marked_fullscreen};
use crate::platform::{BadgeSnapshot, BandCause, set_marked_fullscreen, taskbar_badges_shown};

/// What the UI thread keeps of the badges.
#[derive(Default)]
pub(in crate::app::state) struct BadgeSide {
    /// The newest book taken from the tray thread.
    pub(in crate::app::state) book: BadgeSnapshot,
    /// Windows' "Show badges on taskbar apps" is off: overlays are not drawn.
    pub(in crate::app::state) overlays_hidden: bool,
    /// Each window's overlay before its newest, by the window's bits.
    pub(in crate::app::state) previous: Vec<(isize, u64)>,
    /// Overlay pictures asked of the imagery worker, and those that never
    /// decode, by key.
    pub(in crate::app::state) asked: Vec<u64>,
    pub(in crate::app::state) refused: Vec<u64>,
    /// Overlay pictures on the device, by key and the sequence they show.
    pub(in crate::app::state) held: Vec<(u64, u64)>,
    /// What following the calls keeps.
    pub(in crate::app::state) calls: CallLedger,
    /// The windows marked fullscreen, as last handed to the bars' rule.
    pub(in crate::app::state) fullscreen: Vec<isize>,
    /// Toolbar icons asked of the imagery worker, by key, and every toolbar
    /// picture asked for or put on the device, by key and its toolbar's
    /// change.
    pub(in crate::app::state) thumb_asked: Vec<u64>,
    pub(in crate::app::state) thumb_held: Vec<(u64, u64)>,
    /// What following the requests to leave windows off remembers.
    pub(in crate::app::state) asked_off: AskedOffMemory,
}

/// Whether `book` belongs to the take of the role `role_epoch` names and
/// was sent while the tray still held it.
fn belongs(book: &BadgeSnapshot, role_epoch: u64) -> bool {
    book.held && book.role_epoch == role_epoch
}

/// Each window's overlay before its newest, from the book that shows
/// (`before`) to the one that comes (`after`): a window whose overlay
/// changed keeps the one it showed, a cleared or unchanged one keeps what it
/// kept, and a window with no overlay keeps nothing.
pub(super) fn previous_overlays(before: &BadgeSnapshot, after: &BadgeSnapshot, kept: &[(isize, u64)]) -> Vec<(isize, u64)> {
    let overlay_of = |book: &BadgeSnapshot, window: isize| {
        let record = book.records.iter().find(|record| record.window == window)?;
        record.overlay.as_ref().map(|overlay| overlay.sequence)
    };
    after
        .records
        .iter()
        .filter_map(|record| {
            let newest = record.overlay.as_ref()?.sequence;
            match overlay_of(before, record.window) {
                Some(shown) if shown != newest => Some((record.window, shown)),
                _ => kept.iter().find(|(window, _)| *window == record.window).copied(),
            }
        })
        .collect()
}

impl AppState {
    /// Take the newest badge book, when the tray thread left one for this
    /// take of the role; read Windows' badge switch again.
    pub(super) fn take_badges(&mut self) {
        self.follow_badge_switch();
        let Some(host) = self.tray.role.host() else {
            return;
        };
        let role_epoch = host.role_epoch();
        let Some(book) = host.take_badges() else {
            return;
        };
        if !belongs(&book, role_epoch) {
            return;
        }
        let calls = &mut self.tray.badges.calls;
        let now = calls.now();
        if calls.note_round((book.role_epoch, book.round), now) {
            self.windows.model.keep_calls(now);
        }
        self.tray.badges.take_book(book, &self.render_device);
        self.refresh_window_lists();
    }

    /// Ask the windows the model took after its serial was `since`, and the
    /// `uncloaked` ones that came back to this desktop, to send their badges
    /// again: Explorer's taskbar does as it makes a window's button, and an
    /// app that sent them while hidden sends them anew.
    pub(in crate::app::state) fn ask_new_windows_for_badges(&self, since: u64, uncloaked: &[isize]) {
        let windows = windows_to_ask(self.windows.model.entries(), since, uncloaked, self.tray.role.holds());
        if let Some(host) = self.tray.role.host().filter(|_| !windows.is_empty()) {
            host.ask_badges(&windows);
        }
    }

    /// Forget every badge, let go of their pictures and of what was asked of
    /// them: the role was given back, and the next take's book numbers its
    /// pictures from the start again under its own take. The progress calls
    /// go with them, unseen or not, and the next take's answers start over.
    pub(super) fn clear_badges(&mut self) {
        give_back_calls(self);
    }

    /// Follow what apps asked the taskbar about their windows, from the
    /// newest book: the windows asked off leave the lists, and those marked
    /// fullscreen step the bars of their screen aside while in front.
    pub(super) fn follow_window_marks(&mut self) {
        self.windows.model.follow_asked_off(&self.tray.badges.book.marks, &mut self.tray.badges.asked_off);
        let fullscreen = marked_fullscreen(self.windows.model.entries(), &self.tray.badges.book.marks);
        if fullscreen != self.tray.badges.fullscreen {
            self.tray.badges.fullscreen.clone_from(&fullscreen);
            set_marked_fullscreen(fullscreen);
            self.follow_fullscreen(BandCause::MarkedFullscreen);
        }
    }

    /// Read Windows' badge switch onto every bar.
    pub(super) fn follow_badge_switch(&mut self) {
        let hidden = !taskbar_badges_shown();
        self.tray.badges.overlays_hidden = hidden;
        for bar in &mut self.bars {
            if bar.bar.set_overlays_hidden(hidden) {
                bar.handle.invalidate_all();
            }
        }
        self.refresh_start_badges();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BadgeSide, BadgeSnapshot, belongs, previous_overlays};
    use crate::tray::{BadgeRecord, Overlay, ProcessStamp};
    use std::sync::Arc;

    fn book(role_epoch: u64, held: bool) -> BadgeSnapshot {
        BadgeSnapshot { role_epoch, held, round: 0, ..BadgeSnapshot::default() }
    }

    /// A book of no pictures with each window's overlay sequence.
    fn overlays(windows: &[(isize, Option<u64>)]) -> BadgeSnapshot {
        let records = windows
            .iter()
            .map(|(window, sequence)| BadgeRecord {
                window: *window,
                process: ProcessStamp { id: 1, started: 1 },
                overlay: sequence.map(|sequence| Overlay { picture: Arc::new(fake_picture()), sequence, confirmed: 0, description: None }),
                progress: None,
            })
            .collect();
        BadgeSnapshot { role_epoch: 1, held: true, round: 0, records, ..BadgeSnapshot::default() }
    }

    fn fake_picture() -> crate::platform::TrayIconCopy {
        crate::platform::TrayIconCopy::for_test()
    }

    #[test]
    fn a_book_counts_only_for_its_own_take_while_the_role_is_held() {
        assert!(belongs(&book(3, true), 3));
        assert!(!belongs(&book(2, true), 3), "an earlier take's book is stale");
        assert!(!belongs(&book(3, false), 3), "sent after the tray let go");
    }

    #[test]
    fn the_side_starts_empty_with_overlays_shown() {
        let side = BadgeSide::default();
        assert!(side.book.records.is_empty() && !side.overlays_hidden && !side.book.held);
    }

    #[test]
    fn a_changed_overlay_keeps_the_one_it_showed_and_a_clear_keeps_nothing() {
        let before = overlays(&[(1, Some(5)), (2, Some(6)), (3, Some(7))]);
        let after = overlays(&[(1, Some(9)), (2, Some(6)), (3, None)]);
        assert_eq!(previous_overlays(&before, &after, &[]), [(1, 5)]);
        let kept = previous_overlays(&before, &after, &[(2, 4), (3, 2)]);
        assert_eq!(kept, [(1, 5), (2, 4)], "unchanged keeps what it kept; a clear shows nothing at once");
        assert!(previous_overlays(&after, &overlays(&[]), &kept).is_empty(), "gone windows keep nothing");
    }
}
