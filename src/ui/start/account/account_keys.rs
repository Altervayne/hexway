//! The account's keys on Home: Tab reaches it first in the side panel, after
//! the page bar; Enter opens its menu with the first row selected. A tip the
//! pointer rested toward goes when the focus moves.

// -- Crate Imports --
use crate::ui::start::Start;

impl Start {
    /// The focus moved by a key: the tip on its way goes.
    pub(in crate::ui::start) fn focus_arrived(&mut self) {
        self.account.tip = None;
    }
}
