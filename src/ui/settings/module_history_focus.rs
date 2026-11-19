//! Where the keyboard's focus goes in the history window. Tab walks the
//! rail, its links (Remove missing while a file is missing, Clear history or
//! its confirm), the search, the copy format of the Colours view, the sort,
//! the view toggle where there is one and the list (or the button of an
//! empty list), then the Colours view's column (Pick, its formats, Swap
//! while one colour is set against another); over a selection of several the
//! strip is the selection's (Remove, Delete files or its confirm, the link
//! that selects none). The sheet's confirm and the toast's Undo come last
//! while they show. Taking the list puts the cursor on its first row; taking
//! the search selects its text.

// -- Crate Imports --
use super::SettingsView;
use super::outcome::SettingsOutcome;
use super::target::Target;
use crate::ui::controls::TextEdit;
use crate::ui::module_history::{Asked, Empty, HistoryWindowState, WindowTarget};

/// The confirm's two buttons, as stops.
const CONFIRM_STOPS: [WindowTarget; 2] = [WindowTarget::ConfirmGo, WindowTarget::ConfirmCancel];
/// The stops that come and go with what the window holds.
const COME_AND_GO: [WindowTarget; 14] = [
    WindowTarget::RemoveMissing,
    WindowTarget::ClearHistory,
    WindowTarget::StripRemove,
    WindowTarget::StripDelete,
    WindowTarget::SelectNone,
    WindowTarget::ConfirmGo,
    WindowTarget::ConfirmCancel,
    WindowTarget::Undo,
    WindowTarget::FormatSeg,
    WindowTarget::ColourPick,
    WindowTarget::ColourFormat(0),
    WindowTarget::ColourFormat(1),
    WindowTarget::ColourFormat(2),
    WindowTarget::ColourSwap,
];

/// Which of the confirms is open, as the stops see it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asking {
    None,
    Sheet,
    Strip,
    Rail,
}

/// The confirm `state` has open.
fn asking(state: &HistoryWindowState) -> Asking {
    match state.confirm().map(|confirm| &confirm.asked) {
        None => Asking::None,
        Some(Asked::Delete(_)) => Asking::Sheet,
        Some(Asked::DeleteMany(_)) => Asking::Strip,
        Some(Asked::Clear { .. }) => Asking::Rail,
    }
}

impl SettingsView {
    /// Take the focus to the list, the cursor on its first row.
    pub(super) fn modules_enter_list(&mut self) -> SettingsOutcome {
        let viewport = self.modules_viewport();
        if let Some(state) = self.modules.as_mut() {
            if state.empty().is_none() {
                state.cursor_end(false, viewport);
            }
        }
        self.focus = Some(Target::ModulesHistory(WindowTarget::List));
        self.caret = None;
        SettingsOutcome::redraw(true)
    }

    /// The stops of Tab, in the order the window reads.
    pub(super) fn modules_stops(&self) -> Vec<WindowTarget> {
        let Some(state) = self.modules.as_ref() else {
            return vec![WindowTarget::Rail];
        };
        let open = asking(state);
        let mut stops = vec![WindowTarget::Rail];
        match open {
            Asking::Rail => stops.extend(CONFIRM_STOPS),
            _ => {
                stops.extend((!state.missing_keys().is_empty()).then_some(WindowTarget::RemoveMissing));
                stops.extend(state.offers_clear().then_some(WindowTarget::ClearHistory));
            }
        }
        if state.selection_len() > 1 {
            match open {
                Asking::Strip => stops.extend(CONFIRM_STOPS),
                _ => {
                    stops.push(WindowTarget::StripRemove);
                    stops.extend((!state.deletable_selected().is_empty()).then_some(WindowTarget::StripDelete));
                    stops.push(WindowTarget::SelectNone);
                }
            }
            stops.push(WindowTarget::List);
        } else {
            stops.push(WindowTarget::Search);
            stops.extend(state.colours_view().then_some(WindowTarget::FormatSeg));
            // The sort and the toggle lie under a sheet that lies over the list; a docked one leaves
            // them reachable. The sheet's Close cell is no stop: Esc puts the sheet away.
            if state.sheet_key().is_none() || state.docked_now() {
                stops.extend([WindowTarget::Sort].into_iter().chain(state.shows_toggle().then_some(WindowTarget::Toggle)));
            }
            match state.empty() {
                Some(Empty::NoMatch) => stops.push(WindowTarget::ClearSearch),
                Some(Empty::Filter(_)) => stops.push(WindowTarget::ShowAll),
                Some(Empty::Nothing) => {}
                None => stops.push(WindowTarget::List),
            }
            if open == Asking::Sheet {
                stops.extend(CONFIRM_STOPS);
            }
        }
        stops.extend(self.modules_dock_stops());
        stops.extend(state.toast().removed.map(|_| WindowTarget::Undo));
        stops
    }

    /// A focus on a control the window no longer has (a link, a button of
    /// the strip, a confirm's, Undo) goes to the list, or to the rail when
    /// there is no list: one that went never keeps the keys.
    pub(super) fn modules_settle_focus(&mut self) {
        let Some(target) = self.modules_focus().filter(|target| COME_AND_GO.contains(target)) else {
            return;
        };
        let stops = self.modules_stops();
        if !stops.contains(&target) {
            let home = if stops.contains(&WindowTarget::List) { WindowTarget::List } else { WindowTarget::Rail };
            self.focus = Some(Target::ModulesHistory(home));
        }
    }

    /// Tab or Shift+Tab: the next stop round the window.
    pub(super) fn modules_move_focus(&mut self, forward: bool) -> SettingsOutcome {
        let stops = self.modules_stops();
        let at = stops.iter().position(|stop| self.modules_focus() == Some(*stop));
        let next = match (at, forward) {
            (Some(at), true) => (at + 1) % stops.len(),
            (Some(at), false) => (at + stops.len() - 1) % stops.len(),
            (None, true) => 0,
            (None, false) => stops.len() - 1,
        };
        self.modules_take_focus(stops[next])
    }

    /// Give `stop` the focus; the search is taken with its text selected, and
    /// the list with its first row under the cursor.
    pub(super) fn modules_take_focus(&mut self, stop: WindowTarget) -> SettingsOutcome {
        self.focus = Some(Target::ModulesHistory(stop));
        self.caret = None;
        match stop {
            WindowTarget::Search => {
                self.modules_search_edit(TextEdit::select_all);
            }
            WindowTarget::List => return self.modules_enter_list(),
            _ => {}
        }
        SettingsOutcome::redraw(true)
    }
}
