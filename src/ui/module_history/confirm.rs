//! The inline confirm of the history window's two acts that ask first:
//! sending files to the Recycle Bin (the sheet's Delete file, the menu's,
//! and Delete files over a selection) and Clear history. It opens in place
//! of what asked, arms 400 ms after it opened, and only an input that began
//! after it armed accepts it: a key's repeat never does, and an Enter that
//! opened it, or went down before it armed, must be up first. It acts on the
//! entries' keys it gathered as it opened, and holds only while they are what
//! it would gather now: an entry gone, a count that moved, another filter or
//! selection close it, and so do the window's resize and its loss of the
//! foreground. The keys the other removals take are here too: the selection
//! (the strip's Remove), the selection or else the entry under the cursor
//! (the Delete key), and every entry whose file is missing.

// -- Std Imports --
use std::collections::HashSet;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::HistoryAction;
use super::model::{HistoryFilter, HistoryKind};
use super::state::HistoryWindowState;
use crate::ui::start::Arming;

/// How long a confirm waits before it can be accepted.
pub(super) const CONFIRM_DELAY: Duration = Duration::from_millis(400);

/// What a confirm asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Asked {
    /// Delete the file of the entry the sheet is on, under this key.
    Delete(u64),
    /// Delete the files of the selected entries that may go: their keys.
    DeleteMany(Vec<u64>),
    /// Clear every entry the filter lists, or the search shows: their keys,
    /// and how many of them are clipboard-only images the history keeps.
    Clear { keys: Vec<u64>, images: usize },
}

/// An open confirm, and the selection it opened over.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct Confirm {
    pub(in crate::ui) asked: Asked,
    selected: Vec<u64>,
    arming: Arming,
}

impl HistoryWindowState {
    /// The keys of the selected entries whose file may be deleted, in the
    /// order shown.
    pub(in crate::ui) fn deletable_selected(&self) -> Vec<u64> {
        self.shown_keys().into_iter().filter(|key| self.is_selected(*key) && self.row(*key).is_some_and(|item| item.deletable)).collect()
    }

    /// The keys of every entry the filter lists, and how many of them are
    /// clipboard-only images the history keeps. While a search is typed, only
    /// the entries it shows.
    pub(in crate::ui) fn clear_subject(&self) -> (Vec<u64>, usize) {
        let shown: HashSet<u64> = if self.searching() { self.shown_keys().into_iter().collect() } else { HashSet::new() };
        let within = |key: u64| !self.searching() || shown.contains(&key);
        let items: Vec<_> = self
            .model
            .items()
            .filter(|item| self.filter.admits(item) && item.kind != HistoryKind::Favourite && within(item.row.key))
            .collect();
        let images = items.iter().filter(|item| item.kept_image).count();
        (items.iter().map(|item| item.row.key).collect(), images)
    }

    /// The keys of every entry whose file was found missing, whatever the
    /// filter and the search.
    pub(in crate::ui) fn missing_keys(&self) -> Vec<u64> {
        self.model.items().filter(|item| item.missing).map(|item| item.row.key).collect()
    }

    /// The selected entries' keys, in the order shown: what the strip's
    /// Remove takes.
    pub(in crate::ui) fn selected_keys(&self) -> Vec<u64> {
        self.shown_keys().into_iter().filter(|key| self.is_selected(*key)).collect()
    }

    /// What a removal takes of `keys`: every entry but a starred colour,
    /// which is no entry of the history.
    pub(in crate::ui) fn removable(&self, keys: Vec<u64>) -> Vec<u64> {
        keys.into_iter().filter(|key| self.row(*key).is_some_and(|item| item.kind != HistoryKind::Favourite)).collect()
    }

    /// What the Delete key takes: the selection, else the entry under the
    /// cursor.
    pub(in crate::ui) fn removal_keys(&self) -> Vec<u64> {
        let selected = self.selected_keys();
        if !selected.is_empty() {
            return self.removable(selected);
        }
        self.removable(self.cursor_row().map(|item| vec![item.row.key]).unwrap_or_default())
    }

    /// Whether the rail offers Clear history: under every filter but
    /// Favourites, which lists starred colours a Clear must never seem to
    /// touch.
    pub(in crate::ui) fn offers_clear(&self) -> bool {
        self.filter != HistoryFilter::Favourites && !self.clear_subject().0.is_empty()
    }

    /// Whether `asked` is what a confirm would ask now.
    fn still_asks(&self, asked: &Asked) -> bool {
        match asked {
            Asked::Delete(key) => self.sheet_key() == Some(*key) && self.row(*key).is_some_and(|item| item.deletable),
            Asked::DeleteMany(keys) => self.selection_len() > 1 && !keys.is_empty() && self.deletable_selected() == *keys,
            Asked::Clear { keys, images } => self.offers_clear() && !keys.is_empty() && self.clear_subject() == (keys.clone(), *images),
        }
    }

    /// The open confirm, while it still asks what it opened on, over the
    /// same selection.
    pub(in crate::ui) fn confirm(&self) -> Option<&Confirm> {
        self.confirm.as_ref().filter(|confirm| confirm.selected == self.selected_keys() && self.still_asks(&confirm.asked))
    }

    /// Open the confirm on `asked` at `now`; `enter_down` when an Enter still
    /// held opened it. Whether it opened: there is something to ask.
    pub(in crate::ui) fn ask(&mut self, asked: Asked, enter_down: bool, now: Instant) -> bool {
        if !self.still_asks(&asked) {
            return false;
        }
        let selected = self.selected_keys();
        self.confirm = Some(Confirm { asked, selected, arming: Arming::begin(now, enter_down).at_least(CONFIRM_DELAY) });
        true
    }

    /// Close the confirm. Whether one was open.
    pub(in crate::ui) fn cancel_confirm(&mut self) -> bool {
        self.confirm.take().is_some()
    }

    /// An input that began at `began` accepts the confirm, by a key when
    /// `enter`: what it asks the application for, when it is armed and still
    /// asks what it opened on. It closes then.
    pub(in crate::ui) fn accept_confirm(&mut self, began: Instant, enter: bool) -> Option<HistoryAction> {
        if enter {
            self.confirm.as_mut()?.arming.enter_pressed(began);
        }
        let asked = self.confirm().filter(|confirm| confirm.arming.is_armed(began))?.asked.clone();
        self.confirm = None;
        Some(match asked {
            Asked::Delete(key) => HistoryAction::Delete(vec![key]),
            Asked::DeleteMany(keys) => HistoryAction::Delete(keys),
            Asked::Clear { keys, .. } => HistoryAction::Clear(keys),
        })
    }

    /// Enter came up. Whether that changed anything.
    pub(in crate::ui) fn confirm_enter_released(&mut self) -> bool {
        self.confirm.as_mut().is_some_and(|confirm| confirm.arming.enter_released())
    }

    /// How far the open confirm is through its arming at `now`, while it has
    /// not armed.
    pub(in crate::ui) fn arming_share(&self, now: Instant) -> Option<f32> {
        let confirm = self.confirm()?;
        confirm.arming.arms_at().map(|_| confirm.arming.share(now))
    }

    /// Close a confirm that no longer asks what it opened on, so it never
    /// comes back armed.
    pub(in crate::ui) fn settle_confirm(&mut self) {
        if self.confirm.is_some() && self.confirm().is_none() {
            self.confirm = None;
        }
    }

    /// Select the entry under `key` alone and show its sheet, as the menu's
    /// Delete file does before it asks.
    pub(in crate::ui) fn show_alone(&mut self, key: u64) {
        let before = self.shape(Some(key));
        self.picks.selection.only(key);
        self.picks.dismissed = None;
        self.cursor = Some(key);
        self.reflow(before);
    }

    /// Age the open confirm by `elapsed`, as if that much time had passed.
    #[cfg(test)]
    pub(in crate::ui) fn age_confirm(&mut self, elapsed: Duration) {
        if let Some(confirm) = self.confirm.as_mut() {
            confirm.arming = confirm.arming.aged(elapsed);
        }
    }
}
