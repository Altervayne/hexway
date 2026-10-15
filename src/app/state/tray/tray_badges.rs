//! The badge book on the UI side. Each hand-over from the tray thread is a
//! whole book and replaces the last; a wake with no new book keeps it. A
//! book from an earlier take of the role, or one sent after the tray let go,
//! is dropped, and giving the role back empties the book in the same step as
//! the tray. Windows' badge switch is read here too: off hides overlays when
//! drawn, never progress, and the book keeps every badge either way.

// -- Crate Imports --
use super::super::AppState;
use crate::platform::{BadgeSnapshot, taskbar_badges_shown};

/// What the UI thread keeps of the badges.
#[derive(Default)]
pub(in crate::app::state) struct BadgeSide {
    /// The newest book taken from the tray thread.
    pub(in crate::app::state) book: BadgeSnapshot,
    /// Windows' "Show badges on taskbar apps" is off: overlays are not drawn.
    pub(in crate::app::state) overlays_hidden: bool,
}

/// Whether `book` belongs to the take of the role `role_epoch` names and
/// was sent while the tray still held it.
fn belongs(book: &BadgeSnapshot, role_epoch: u64) -> bool {
    book.held && book.role_epoch == role_epoch
}

impl AppState {
    /// Take the newest badge book, when the tray thread left one for this
    /// take of the role; read Windows' badge switch again.
    pub(super) fn take_badges(&mut self) {
        self.tray.badges.overlays_hidden = !taskbar_badges_shown();
        let Some(host) = self.tray.role.host() else {
            return;
        };
        let role_epoch = host.role_epoch();
        let Some(book) = host.take_badges() else {
            return;
        };
        if belongs(&book, role_epoch) {
            self.tray.badges.book = book;
        }
    }

    /// Forget every badge: the role was given back.
    pub(super) fn clear_badges(&mut self) {
        self.tray.badges.book = BadgeSnapshot::default();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BadgeSide, BadgeSnapshot, belongs};

    fn book(role_epoch: u64, held: bool) -> BadgeSnapshot {
        BadgeSnapshot { role_epoch, held, records: Vec::new() }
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
}
