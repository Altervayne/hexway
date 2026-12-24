//! The rules in force now, set by the UI thread and asked by the store's
//! worker before it keeps each copy. A copy handed over keeps the number of
//! the span it was made in; a pause, or recording turned off, ends the span,
//! so nothing made before it is kept even once recording goes on.

// -- Std Imports --
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

// -- Crate Imports --
use crate::platform::WatchRules;

#[derive(Default)]
pub(super) struct StandingRules(Mutex<Standing>);

#[derive(Default)]
struct Standing {
    span: u64,
    rules: Option<Arc<WatchRules>>,
}

impl StandingRules {
    /// Follow `rules`; `None` ends the span.
    pub(super) fn set(&self, rules: Option<&WatchRules>) {
        let mut standing = self.held();
        standing.span += u64::from(rules.is_none());
        standing.rules = rules.cloned().map(Arc::new);
    }

    pub(super) fn span(&self) -> u64 {
        self.held().span
    }

    /// The rules for a copy made in `span`, `None` when it is not kept.
    pub(super) fn of_span(&self, span: u64) -> Option<Arc<WatchRules>> {
        let standing = self.held();
        standing.rules.clone().filter(|_| standing.span == span)
    }

    fn held(&self) -> MutexGuard<'_, Standing> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
