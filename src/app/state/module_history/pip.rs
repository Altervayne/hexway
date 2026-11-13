//! The History element's dot, owned by Hexway's UI thread: it lights when an
//! entry made after the history was last opened is known, whether the entry
//! was noted here or found by the reader (a module program's own, made while
//! Hexway ran or not). It clears when the history is opened, which also
//! keeps `last_opened` in `state.ini` through the settings writer, off this
//! thread. A module program never lights it and never writes the time.

// -- Std Imports --
use std::time::{SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::super::AppState;
use crate::app::module_history::FeedItem;
use crate::app::settings_writer::WriterCommand;
use crate::config::HistorySeen;

/// What decides the dot: when the history was last opened, and the newest
/// entry known to exist.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct HistoryPip {
    seen: HistorySeen,
    /// The newest `created` of any entry known, in seconds since 1970 UTC.
    newest: Option<i64>,
    /// The value `state.ini` holds as far as is known: read at start, or
    /// last sent to be written.
    stored: Option<i64>,
}

impl HistoryPip {
    /// A pip that starts from `seen`, as kept on disk.
    pub(super) fn from_seen(seen: HistorySeen) -> HistoryPip {
        HistoryPip { seen, newest: None, stored: seen.last_opened }
    }

    /// Whether something unseen is in.
    pub(super) fn lit(&self) -> bool {
        self.seen.lights_for(self.newest)
    }

    /// An entry made at `created` is known.
    pub(super) fn learn(&mut self, created: i64) {
        self.newest = self.newest.max(Some(created));
    }

    /// The history was opened at `now`: the dot clears. The instant kept
    /// is never before the newest entry or the one kept before, so a clock
    /// set back can neither leave the dot lit after the history was seen
    /// nor lower what was stored. Returns what to write, or `None` when
    /// `state.ini` already holds it.
    pub(super) fn opened(&mut self, now: i64) -> Option<HistorySeen> {
        let kept = [self.newest, self.seen.last_opened].into_iter().flatten().fold(now, i64::max);
        self.seen = HistorySeen { last_opened: Some(kept) };
        (self.stored.replace(kept) != Some(kept)).then_some(self.seen)
    }
}

/// The newest `created` among the entries of a list; colours picked have no
/// part in the dot.
pub(super) fn newest_entry(feed: &[FeedItem]) -> Option<i64> {
    feed.iter().filter(|item| matches!(item, FeedItem::Entry(_))).map(FeedItem::created).max()
}

impl AppState {
    /// Take the dot's last state from `state.ini` and ask the reader for
    /// the newest entry the stores hold; its answer lights the dot. Hexway
    /// only.
    pub(in crate::app::state) fn start_history_pip(&mut self) {
        if self.role.is_module() {
            return;
        }
        self.module_history.pip = HistoryPip::from_seen(self.screens.state.history_seen);
        self.read_module_history(Vec::new());
    }

    /// Whether the History element shows its dot.
    pub(in crate::app::state) fn history_unseen(&self) -> bool {
        self.module_history.pip.lit()
    }

    /// An entry made at `created` was noted.
    pub(in crate::app::state) fn light_history_pip(&mut self, created: i64) {
        if self.role.is_module() {
            return;
        }
        self.module_history.pip.learn(created);
        self.show_history_pip();
    }

    /// Hand every bar the dot's state; a bar whose element changed repaints
    /// once.
    pub(in crate::app::state) fn show_history_pip(&mut self) {
        let unseen = self.history_unseen();
        for bar in &mut self.bars {
            if bar.bar.set_history_unseen(unseen) {
                bar.handle.invalidate_all();
            }
        }
    }

    /// The history was opened from a bar: the dot clears, and the instant
    /// is kept in `state.ini`.
    pub(in crate::app::state) fn note_history_opened(&mut self, now: SystemTime) {
        let seconds = now.duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX));
        let to_write = self.module_history.pip.opened(seconds);
        self.show_history_pip();
        let Some(seen) = to_write else {
            return;
        };
        match (&self.workers.settings_writer, &self.screens.state_path) {
            (Some(writer), Some(path)) => {
                let _ = writer.command_sender().send(WriterCommand::HistorySeen(path.clone(), seen));
            }
            _ if !std::mem::replace(&mut self.module_history.said.no_state, true) => {
                eprintln!("hexway: state.ini is not saved; the History dot may light for what you saw");
            }
            _ => {}
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HistoryPip, newest_entry};
    use crate::app::module_history::{FeedItem, entry_of_measure};
    use crate::config::module_history::EntryId;
    use crate::config::{HexColour, HistorySeen, RulerMode};

    const NOON: i64 = 1_794_560_400;

    fn entry_at(created: i64, counter: u16) -> FeedItem {
        let id = EntryId::from_parts(created, 5, counter).expect("in range");
        FeedItem::Entry(entry_of_measure(id, created, RulerMode::Box, (1, 1), "1"))
    }

    #[test]
    fn an_entry_after_the_last_opening_lights_the_dot_and_opening_clears_it() {
        let mut pip = HistoryPip::from_seen(HistorySeen { last_opened: Some(NOON) });
        assert!(!pip.lit(), "nothing known yet");
        pip.learn(NOON - 5);
        assert!(!pip.lit(), "an older entry");
        pip.learn(NOON + 30);
        assert!(pip.lit());
        let kept = pip.opened(NOON + 60);
        assert_eq!(kept, Some(HistorySeen { last_opened: Some(NOON + 60) }));
        assert!(!pip.lit());
        pip.learn(NOON + 61);
        assert!(pip.lit(), "the next entry lights it again");
    }

    #[test]
    fn a_clock_set_back_cannot_leave_the_dot_lit_after_opening() {
        let mut pip = HistoryPip::from_seen(HistorySeen::default());
        pip.learn(NOON + 3600);
        assert!(pip.lit(), "never opened");
        let kept = pip.opened(NOON);
        assert_eq!(kept, Some(HistorySeen { last_opened: Some(NOON + 3600) }), "a future newest is stored");
        assert!(!pip.lit());
    }

    #[test]
    fn opening_never_lowers_what_was_stored() {
        let mut pip = HistoryPip::from_seen(HistorySeen { last_opened: Some(NOON + 500) });
        assert_eq!(pip.opened(NOON), None, "an older now: the stored instant stands, nothing to write");
        assert_eq!(pip.seen.last_opened, Some(NOON + 500));
        assert_eq!(pip.opened(NOON + 600), Some(HistorySeen { last_opened: Some(NOON + 600) }));
        assert_eq!(pip.opened(NOON + 100), None, "and it does not regress after a later one");
        assert_eq!(pip.seen.last_opened, Some(NOON + 600));
    }

    #[test]
    fn the_same_value_is_not_sent_twice() {
        let mut pip = HistoryPip::from_seen(HistorySeen::default());
        assert!(pip.opened(NOON).is_some());
        assert_eq!(pip.opened(NOON), None, "the same second again");
        let mut same = HistoryPip::from_seen(HistorySeen { last_opened: Some(NOON) });
        assert_eq!(same.opened(NOON), None, "what was read is what is stored");
        assert!(same.opened(NOON + 1).is_some());
    }

    #[test]
    fn the_newest_of_a_list_counts_entries_and_never_colours() {
        let feed = [
            FeedItem::Colour { colour: HexColour { red: 1, green: 2, blue: 3 }, picked: NOON + 900 },
            entry_at(NOON + 10, 1),
            entry_at(NOON + 5, 2),
        ];
        assert_eq!(newest_entry(&feed), Some(NOON + 10));
        assert_eq!(newest_entry(&[]), None);
        assert_eq!(newest_entry(&feed[..1]), None);
    }
}
