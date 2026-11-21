//! What the person picks in the history window: a click on a row or a cell
//! selects it (Ctrl adds or takes away, Shift takes the run, a second click
//! opens it), the detail sheet follows the one selected entry, the view
//! toggle and the link that selects none act, and a secondary click or the
//! menu key opens the context menu on an entry. Everything acts by the
//! entry's key, and an act is asked of the entry only while the list still
//! offers it. The menu takes every key while it is open.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::geometry::TITLE_HEIGHT;
use super::outcome::SettingsOutcome;
use super::target::Target;
use crate::render::LogicalPoint;
use crate::ui::module_history::{HistoryView, ThumbBox, WindowTarget};
use crate::ui::start::{StartKey, StartModifiers};
use crate::ui::status::RowThumb;

impl SettingsView {
    /// The view the pictures are shown in, a grid or a list.
    pub fn modules_view(&self) -> HistoryView {
        self.modules.as_ref().map_or_else(HistoryView::default, |state| state.view())
    }

    /// Show the pictures as `view`.
    pub fn modules_set_view(&mut self, view: HistoryView) {
        if let Some(state) = self.modules.as_mut() {
            state.set_view(view);
        }
    }

    /// The box the pictures of the rows on screen draw in.
    pub fn modules_thumb_box(&self) -> ThumbBox {
        self.modules.as_ref().map_or(ThumbBox::Row, |state| state.thumb_box())
    }

    /// The key of the entry the detail sheet is on.
    pub fn modules_sheet_key(&self) -> Option<u64> {
        self.modules.as_ref()?.sheet_key()
    }

    /// Take the picture the sheet's preview draws. Whether it changed.
    pub fn modules_set_preview(&mut self, preview: Option<(u64, RowThumb)>) -> bool {
        self.modules.as_mut().is_some_and(|state| state.set_preview(preview))
    }

    /// The window was sized, or its scale changed: the grid's columns follow
    /// its width, and a menu, which would be left where it opened, closes,
    /// as does a confirm.
    pub(super) fn modules_resized(&mut self) {
        let width = self.size.width;
        if let Some(state) = self.modules.as_mut() {
            state.resized(width);
            state.close_menu();
            state.cancel_confirm();
        }
        self.modules_settle_focus();
    }

    /// The window lost the foreground: its menu and its confirm close.
    pub(super) fn modules_deactivated(&mut self) {
        if let Some(state) = self.modules.as_mut() {
            state.close_menu();
            state.cancel_confirm();
        }
        self.modules_settle_focus();
    }

    /// A primary press at `now` that is the second click of a double click
    /// whose first moved the cells: the entry the first picked opens, wherever
    /// it sits now, and the press is not hit-tested. `None` for any other.
    pub(super) fn modules_double_after_reflow(&mut self, modifiers: StartModifiers, now: Instant, at: LogicalPoint) -> Option<SettingsOutcome> {
        let state = self.modules.as_mut()?;
        let key = state.double_after_reflow(modifiers, now, at)?;
        let primary = state.row(key)?.row.primary.filter(|primary| primary.enabled)?;
        self.focus = Some(Target::ModulesHistory(WindowTarget::List));
        Some(self.modules_do(key, primary.act))
    }

    /// A primary press held `modifiers`: the click that follows reads them.
    pub(super) fn modules_note_press(&mut self, modifiers: StartModifiers, at: LogicalPoint) {
        if let Some(state) = self.modules.as_mut() {
            state.note_press(modifiers, at);
        }
    }

    /// The system's double-click time.
    pub(super) fn modules_set_double_click(&mut self, within: std::time::Duration) {
        if let Some(state) = self.modules.as_mut() {
            state.set_double_click(within);
        }
    }

    /// What activating a control of the picks does, or `None` for one that
    /// is not theirs. `began` is when the click began.
    pub(super) fn modules_pick_activate(&mut self, target: WindowTarget, began: Instant) -> Option<SettingsOutcome> {
        let state = self.modules.as_mut()?;
        let list = Some(Target::ModulesHistory(WindowTarget::List));
        match target {
            WindowTarget::Row(key) => {
                if state.row(key).is_none() {
                    return Some(SettingsOutcome::unchanged());
                }
                let opens = state.pick(key, state.press_modifiers(), began);
                let primary = state.row(key).and_then(|item| item.row.primary).filter(|primary| primary.enabled);
                self.focus = list;
                Some(match primary {
                    Some(primary) if opens => self.modules_do(key, primary.act),
                    _ => SettingsOutcome::redraw(true),
                })
            }
            WindowTarget::Toggle => {
                let other = if state.view() == HistoryView::Grid { HistoryView::List } else { HistoryView::Grid };
                state.set_view(other);
                Some(SettingsOutcome::redraw(true))
            }
            WindowTarget::ViewChoice(view) => {
                state.set_view(view);
                self.focus = Some(Target::ModulesHistory(WindowTarget::Toggle));
                Some(SettingsOutcome::redraw(true))
            }
            WindowTarget::SelectNone => {
                state.select_none();
                self.focus = list;
                Some(SettingsOutcome::redraw(true))
            }
            WindowTarget::Scrim | WindowTarget::SheetClose => {
                state.dismiss_sheet();
                Some(SettingsOutcome::redraw(true))
            }
            WindowTarget::Sheet => {
                // The cell slid from under the first click of a double click.
                let primary = state.double_on_sheet(began).and_then(|key| Some((key, state.row(key)?.row.primary?)));
                Some(match primary.filter(|(_, primary)| primary.enabled) {
                    Some((key, primary)) => self.modules_do(key, primary.act),
                    None => SettingsOutcome::unchanged(),
                })
            }
            WindowTarget::Menu => Some(SettingsOutcome::unchanged()),
            WindowTarget::SheetAct(act) => {
                let key = state.sheet_key().filter(|key| state.offers(*key, act));
                Some(match key {
                    Some(key) => self.modules_do(key, act),
                    None => SettingsOutcome::unchanged(),
                })
            }
            WindowTarget::SheetMore => {
                let frame = state.frame(self.size, TITLE_HEIGHT);
                Some(SettingsOutcome::redraw(state.open_split_menu(&frame, false)))
            }
            WindowTarget::MenuItem(index) => {
                let chosen = state.menu_action(index);
                state.close_menu();
                Some(match chosen {
                    Some((key, entry)) => self.modules_menu_entry(key, entry, began, false),
                    None => SettingsOutcome::redraw(true),
                })
            }
            WindowTarget::MenuAway => {
                state.close_menu();
                Some(SettingsOutcome::redraw(true))
            }
            _ => None,
        }
    }

    /// A secondary click at `position`: the menu opens on the row or cell
    /// there. With a menu open it only closes it.
    pub(super) fn modules_menu_at(&mut self, position: LogicalPoint) -> SettingsOutcome {
        let hit = self.hit_at(position);
        let Some(state) = self.modules.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        if state.close_menu() {
            return SettingsOutcome::redraw(true);
        }
        let Some(Target::ModulesHistory(WindowTarget::Row(key) | WindowTarget::Action(key, _) | WindowTarget::Dead(key))) = hit else {
            return SettingsOutcome::unchanged();
        };
        let opened = state.open_menu(key, position, false);
        self.focus = Some(Target::ModulesHistory(WindowTarget::List));
        SettingsOutcome::redraw(opened)
    }

    /// The menu key or Shift+F10: the menu opens on the entry the keys act
    /// on, at its lower left, with its keys on the first item that works.
    pub(super) fn modules_menu_by_key(&mut self) -> SettingsOutcome {
        if self.modules_focus() != Some(WindowTarget::List) {
            return SettingsOutcome::unchanged();
        }
        let viewport = self.modules_viewport();
        let size = self.size;
        let Some(state) = self.modules.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        let frame = state.frame(size, TITLE_HEIGHT);
        // An entry scrolled out of view is brought in first, so the menu opens at it.
        let Some(key) = state.cursor() else {
            return SettingsOutcome::unchanged();
        };
        state.reveal_cursor(viewport);
        let opened = state.menu_anchor(key, &frame).is_some_and(|at| state.open_menu(key, at, true));
        SettingsOutcome::redraw(opened)
    }

    /// Alt+Down on the list: the menu of the sheet's split Edit button opens,
    /// its key on Open.
    pub(super) fn modules_split_by_key(&mut self) -> SettingsOutcome {
        let size = self.size;
        let Some(state) = self.modules.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        let frame = state.frame(size, TITLE_HEIGHT);
        SettingsOutcome::redraw(state.open_split_menu(&frame, true))
    }

    /// A key while the menu is open: it takes them all.
    pub(super) fn modules_menu_key(&mut self, key: StartKey, repeat: bool) -> SettingsOutcome {
        let Some(state) = self.modules.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        match key {
            StartKey::Up | StartKey::Down => SettingsOutcome::redraw(state.step_menu(key == StartKey::Down)),
            StartKey::Escape => {
                state.close_menu();
                SettingsOutcome::redraw(true)
            }
            StartKey::Enter if !repeat => match state.menu_selected_action() {
                Some((key, entry)) => {
                    state.close_menu();
                    self.modules_menu_entry(key, entry, Instant::now(), true)
                }
                None => SettingsOutcome::unchanged(),
            },
            _ => SettingsOutcome::unchanged(),
        }
    }

    /// Ctrl+A: every entry shown is selected.
    /// A focus on the sort or the toggle moves to the list, where the
    /// selection shows.
    pub(super) fn modules_select_all(&mut self) -> SettingsOutcome {
        let outcome = SettingsOutcome::redraw(self.modules.as_mut().is_some_and(|state| state.select_all()));
        if matches!(self.modules_focus(), Some(WindowTarget::Sort | WindowTarget::Toggle)) {
            self.focus = Some(Target::ModulesHistory(WindowTarget::List));
        }
        outcome
    }

    /// Whether the context menu is open.
    pub(super) fn modules_menu_open(&self) -> bool {
        self.modules.as_ref().is_some_and(|state| state.menu().is_some())
    }
}
