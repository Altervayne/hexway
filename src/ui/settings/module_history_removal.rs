//! What removes and deletes in the history window, by the entries' keys:
//! Remove from history (the sheet's, the menu's, the selection strip's),
//! Remove missing, and Undo go out at once; Delete file, Delete files and
//! Clear history open their inline confirm first, whose button that acts
//! answers only an input that began after it armed. An opened confirm takes
//! the focus to its Cancel; closing it gives the focus back to what opened
//! it, or to the list. What the window's foot says is handed in here, and
//! whether the pointer rests on it, which holds its count.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::outcome::{SettingsAction, SettingsOutcome};
use super::target::Target;
use crate::ui::module_history::{Asked, HistoryWindowState, MenuEntry, WindowTarget};
use crate::ui::{HistoryAction, HistoryToast};

impl SettingsView {
    /// Take what the window's foot says. Whether it changed.
    pub fn modules_set_toast(&mut self, toast: HistoryToast) -> bool {
        let changed = self.modules.as_mut().is_some_and(|state| state.set_toast(toast));
        self.modules_settle_focus();
        changed
    }

    /// Whether the pointer rests on the toast, which holds its count.
    pub fn modules_toast_rested(&self) -> bool {
        matches!(self.hover, Some(Target::ModulesHistory(WindowTarget::Toast | WindowTarget::Undo)))
    }

    /// Whether an open confirm is still arming, and wants drawing again.
    pub fn modules_arming(&self) -> bool {
        self.modules.as_ref().is_some_and(|state| state.arming_share(Instant::now()).is_some())
    }

    /// What activating a control of a removal does, or `None` for one that
    /// is not one; `began` is when the click or the key began, `enter` when
    /// the key is an Enter, which must come up before a confirm it opened
    /// can be accepted.
    pub(super) fn modules_removal_activate(&mut self, target: WindowTarget, began: Instant, enter: bool) -> Option<SettingsOutcome> {
        let state = self.modules.as_ref()?;
        let (removed, missing) = match target {
            WindowTarget::SheetRemove => (state.sheet_key().into_iter().collect(), false),
            WindowTarget::StripRemove | WindowTarget::ColumnRemove => (state.removable(state.selected_keys()), false),
            WindowTarget::RemoveMissing => (state.missing_keys(), true),
            _ => (Vec::new(), false),
        };
        let asked = match target {
            WindowTarget::SheetRemove | WindowTarget::StripRemove | WindowTarget::ColumnRemove | WindowTarget::RemoveMissing => {
                return Some(self.modules_remove(removed, missing));
            }
            WindowTarget::Undo => return Some(SettingsOutcome::action(SettingsAction::ModulesHistory(HistoryAction::Undo))),
            WindowTarget::Toast => return Some(SettingsOutcome::unchanged()),
            WindowTarget::ConfirmCancel => return Some(self.modules_cancel_confirm()),
            WindowTarget::ConfirmGo => return Some(self.modules_accept_confirm(began, enter)),
            WindowTarget::SheetDelete => Asked::Delete(state.sheet_key()?),
            WindowTarget::StripDelete | WindowTarget::ColumnDelete => Asked::DeleteMany(state.deletable_selected()),
            WindowTarget::ClearHistory if state.offers_clear() => {
                let (keys, images) = state.clear_subject();
                Asked::Clear { keys, images }
            }
            WindowTarget::ClearHistory => return Some(SettingsOutcome::unchanged()),
            _ => return None,
        };
        Some(self.modules_ask(asked, began, enter))
    }

    /// Ask for the entries under `keys` to leave the history, the missing
    /// ones when `missing`; the focus goes to the list, since what had it
    /// may go with them.
    pub(super) fn modules_remove(&mut self, keys: Vec<u64>, missing: bool) -> SettingsOutcome {
        if keys.is_empty() {
            return SettingsOutcome::unchanged();
        }
        self.focus = Some(Target::ModulesHistory(WindowTarget::List));
        let action = if missing { HistoryAction::RemoveMissing(keys) } else { HistoryAction::Remove(keys) };
        SettingsOutcome::action(SettingsAction::ModulesHistory(action))
    }

    /// Enter on a button with the focus: a removal's knows it was an Enter.
    pub(super) fn modules_press_by_enter(&mut self, target: WindowTarget, now: Instant) -> SettingsOutcome {
        let outcome = match self.modules_removal_activate(target, now, true) {
            Some(outcome) => outcome,
            None => return self.modules_activate(target, now),
        };
        self.modules_flush_view_change();
        outcome
    }

    /// The menu's `entry` chosen for the entry under `key`: one of its own
    /// acts, Remove from history, or Delete file, which shows its sheet and
    /// asks there.
    pub(super) fn modules_menu_entry(&mut self, key: u64, entry: MenuEntry, began: Instant, enter: bool) -> SettingsOutcome {
        match entry {
            MenuEntry::Act(action) => self.modules_do(key, action.act),
            MenuEntry::Remove => self.modules_remove(vec![key], false),
            MenuEntry::Delete => {
                if let Some(state) = self.modules.as_mut() {
                    state.show_alone(key);
                }
                self.modules_ask(Asked::Delete(key), began, enter)
            }
        }
    }

    /// Open the confirm on `asked`, its focus on Cancel.
    fn modules_ask(&mut self, asked: Asked, began: Instant, enter: bool) -> SettingsOutcome {
        let opened = self.modules.as_mut().is_some_and(|state| state.ask(asked, enter, began));
        if opened {
            self.focus = Some(Target::ModulesHistory(WindowTarget::ConfirmCancel));
        }
        SettingsOutcome::redraw(opened)
    }

    /// Accept the open confirm by an input that began at `began`.
    fn modules_accept_confirm(&mut self, began: Instant, enter: bool) -> SettingsOutcome {
        let Some(state) = self.modules.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        let home = state.confirm().map(|confirm| home_of(&confirm.asked));
        match state.accept_confirm(began, enter) {
            Some(action) => {
                self.focus = home.map(Target::ModulesHistory);
                SettingsOutcome::action(SettingsAction::ModulesHistory(action))
            }
            None => SettingsOutcome::redraw(true),
        }
    }

    /// Close the open confirm; the focus goes back to what opened it.
    pub(super) fn modules_cancel_confirm(&mut self) -> SettingsOutcome {
        let Some(state) = self.modules.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        let home = state.confirm().map(|confirm| home_of(&confirm.asked));
        let closed = HistoryWindowState::cancel_confirm(state);
        if let Some(home) = home {
            self.focus = Some(Target::ModulesHistory(home));
        }
        SettingsOutcome::redraw(closed)
    }
}

/// Where the focus goes once the confirm on `asked` closes.
fn home_of(asked: &Asked) -> WindowTarget {
    match asked {
        Asked::Clear { .. } => WindowTarget::ClearHistory,
        Asked::Delete(_) | Asked::DeleteMany(_) => WindowTarget::List,
    }
}
