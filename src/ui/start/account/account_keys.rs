//! The account's keys on Home: Tab reaches it between the tiles and the page
//! dots; Enter opens its menu with the first row selected. While the footer
//! line covers the focused account after a change, Tab or Enter ends the line
//! and shows the person again, and does nothing more: the focus never goes
//! to the line's Undo, which Ctrl+Z reaches.

// -- Crate Imports --
use crate::ui::start::{Start, StartKey, StartOutcome, Target};

impl Start {
    /// A key the account takes before Home does, or `None`.
    pub(in crate::ui::start) fn account_key(&mut self, key: StartKey) -> Option<StartOutcome> {
        let covered = self.arrange.footer.is_some() && self.focus == Some(Target::Account);
        if covered && matches!(key, StartKey::Tab | StartKey::Enter) {
            self.arrange.footer = None;
            return Some(StartOutcome::redraw(true));
        }
        None
    }

    /// The focus came to `target` by Tab: on the account, the footer line
    /// gives the person back.
    pub(in crate::ui::start) fn focus_arrived(&mut self, target: Option<Target>) {
        if target == Some(Target::Account) {
            self.arrange.footer = None;
        }
        self.account.tip = None;
    }
}
