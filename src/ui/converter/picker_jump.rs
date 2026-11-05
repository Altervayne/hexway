//! Type-to-jump in the unit picker: the letters typed so far, which clear
//! after a pause, and the unit they lead to. A unit matches by its symbol,
//! its names and the aliases typed for it, in either language, accents and
//! case ignored; a name that starts with the letters comes before one that
//! holds them, and ties go to the picker's own order.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::locale::Catalog;
use crate::ui::start::converter_core::{UnitRef, unit_matches};

/// How long the letters stay after the last one typed.
pub const JUMP_CLEARS_AFTER: Duration = Duration::from_millis(1400);

/// The letters typed since the picker opened or last cleared.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Jump {
    typed: String,
    last: Option<Instant>,
}

impl Jump {
    /// Add `character` at `now`; letters typed after a pause begin again.
    pub(super) fn push(&mut self, character: char, now: Instant) {
        self.settle(now);
        self.typed.push(character);
        self.last = Some(now);
    }

    /// Take the last letter away. Reports whether there was one.
    pub(super) fn pop(&mut self, now: Instant) -> bool {
        self.settle(now);
        let had = self.typed.pop().is_some();
        self.last = if self.typed.is_empty() { None } else { Some(now) };
        had
    }

    /// The letters, while there are some and their time is not up.
    pub(super) fn text(&self, now: Instant) -> Option<&str> {
        let live = self.last.is_some_and(|at| now.saturating_duration_since(at) < JUMP_CLEARS_AFTER);
        (live && !self.typed.is_empty()).then_some(self.typed.as_str())
    }

    pub(super) fn is_empty(&self) -> bool {
        self.typed.is_empty()
    }

    /// Let go of letters whose time is up at `now`: `None` when there were
    /// none, else whether they still show.
    pub(super) fn settle(&mut self, now: Instant) -> Option<bool> {
        let at = self.last?;
        let shows = now.saturating_duration_since(at) < JUMP_CLEARS_AFTER;
        if !shows {
            self.typed.clear();
            self.last = None;
        }
        Some(shows)
    }
}

/// The unit of `listed` that `typed` leads to, if any.
pub(super) fn find(typed: &str, listed: &[UnitRef], catalog: &Catalog) -> Option<UnitRef> {
    let matches = unit_matches(typed, catalog);
    let (best, _) = matches.iter().find(|(_, unit)| listed.contains(unit))?;
    listed.iter().copied().find(|unit| matches.iter().any(|(closeness, found)| found == unit && closeness == best))
}
