//! Editing the side panel from Start's keyboard and its remove buttons: the
//! edits handed to the application, and where the keyboard's focus lands
//! once the panel shows the change: on the item an edit put or moved, on
//! what holds a removed item's place (else the one above, else "+ Add"), on
//! the icon now in a removed icon's place; on "+N" when that place folds
//! into its menu on a short screen. In edit mode Delete removes the
//! focused item or icon, Alt+Shift with Up or Down moves an item and with
//! Left or Right an icon in its row, Enter opens the focused item's menu,
//! and F2 renames a quick command or routine. Nothing changes while
//! `config.ini` sets the panel.

// -- Crate Imports --
use crate::config::SideEdit;
use crate::ui::start::commands::{SideSlot, SideTarget};
use crate::ui::start::edit::NameSubject;
use crate::ui::start::{SideAction, Start, StartAction, StartKey, StartModifiers, StartOutcome, Target};

/// Where the keyboard's focus lands once the panel shows an edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start) enum SideLanding {
    /// On the item at this place, else the one above, else "+ Add".
    Place(usize),
    /// On the icon at this place of the row, else its last; on the item in
    /// the row's place when the row went.
    Icon(usize, usize),
}

impl Start {
    /// Hand the application `edit`, the focus to land as `landing` says.
    pub(in crate::ui::start) fn send_side_edit(&mut self, edit: SideEdit, landing: Option<SideLanding>) -> StartOutcome {
        if self.runs.commands.side_locked {
            return StartOutcome::unchanged();
        }
        self.arrange.side_landing = landing;
        StartOutcome::action(StartAction::SidePanel(SideAction::Edit(edit)))
    }

    /// The panel's items changed: the focus lands where the edit said, and a
    /// focus on a place the panel no longer has moves to the nearest one.
    pub(in crate::ui::start) fn land_side_focus(&mut self) {
        let landing = self.arrange.side_landing.take().or(match self.focus {
            Some(Target::SideItem(index)) if self.runs.commands.side.get(index).is_none() => {
                Some(SideLanding::Place(index))
            }
            Some(Target::SideIcon(index, entry)) if self.side_icon_count(index) <= entry => {
                Some(SideLanding::Icon(index, entry))
            }
            _ => None,
        });
        if let Some(landing) = landing {
            self.focus = Some(self.shown_stop(self.side_landing_stop(landing)));
        }
    }

    /// `stop`, or "+N" when the panel folds it into that menu ("+ Add" when
    /// it has none): the focus never rests on an item it does not draw.
    fn shown_stop(&self, stop: Target) -> Target {
        let first = match stop {
            Target::SideIcon(index, _) => Target::SideIcon(index, 0),
            Target::SideItem(_) => stop,
            _ => return stop,
        };
        let stops = self.side_stops();
        if stops.contains(&first) {
            stop
        } else if stops.contains(&Target::SideMore) {
            Target::SideMore
        } else {
            Target::SideAdd
        }
    }

    /// How many icons the row at `index` shows; none for any other item.
    pub(in crate::ui::start) fn side_icon_count(&self, index: usize) -> usize {
        match self.runs.commands.side.get(index) {
            Some(SideSlot::Icons(entries)) => entries.len(),
            _ => 0,
        }
    }

    /// The stop of the item at `index`: an icon row's first icon, else the
    /// item itself.
    fn side_stop_at(&self, index: usize) -> Option<Target> {
        match self.runs.commands.side.get(index)? {
            SideSlot::Icons(entries) if !entries.is_empty() => Some(Target::SideIcon(index, 0)),
            _ => Some(Target::SideItem(index)),
        }
    }

    fn side_landing_stop(&self, landing: SideLanding) -> Target {
        match landing {
            SideLanding::Icon(index, entry) if self.side_icon_count(index) > 0 => {
                Target::SideIcon(index, entry.min(self.side_icon_count(index) - 1))
            }
            SideLanding::Icon(index, _) | SideLanding::Place(index) => self
                .side_stop_at(index)
                .or_else(|| index.checked_sub(1).and_then(|above| self.side_stop_at(above)))
                .unwrap_or(Target::SideAdd),
        }
    }

    /// A key on a focused side panel item that edits it; `None` when it is
    /// not one.
    pub(in crate::ui::start) fn side_edit_key(&mut self, key: StartKey, modifiers: StartModifiers) -> Option<StartOutcome> {
        let focus = self.focus?;
        let (index, entry) = match focus {
            Target::SideItem(index) => (index, None),
            Target::SideIcon(index, entry) => (index, Some(entry)),
            Target::SideAdd if key == StartKey::Enter => return Some(self.open_side_add(true)),
            _ => return None,
        };
        if !self.arrange.editing {
            return None;
        }
        let moving = modifiers.alt && modifiers.shift;
        let count = self.runs.commands.side.len();
        Some(match (key, entry) {
            (StartKey::Delete, Some(entry)) => {
                self.send_side_edit(SideEdit::RemoveIcon { index, entry }, Some(SideLanding::Icon(index, entry)))
            }
            (StartKey::Delete, None) => self.send_side_edit(SideEdit::Remove { index }, Some(SideLanding::Place(index))),
            (StartKey::Up | StartKey::Down, _) if moving => {
                let to = match key {
                    StartKey::Up => index.checked_sub(1),
                    _ => Some(index + 1).filter(|to| *to < count),
                };
                match to {
                    Some(to) => self.send_side_edit(SideEdit::Move { from: index, to }, Some(SideLanding::Place(to))),
                    None => StartOutcome::unchanged(),
                }
            }
            (StartKey::Left | StartKey::Right, Some(from)) if moving => {
                let to = match key {
                    StartKey::Left => from.checked_sub(1),
                    _ => Some(from + 1).filter(|to| *to < self.side_icon_count(index)),
                };
                match to {
                    Some(to) => {
                        let edit = SideEdit::MoveIcon { index, from, to };
                        self.send_side_edit(edit, Some(SideLanding::Icon(index, to)))
                    }
                    None => StartOutcome::unchanged(),
                }
            }
            (StartKey::Left | StartKey::Right, None) if moving => StartOutcome::unchanged(),
            (StartKey::Enter, _) => self.open_side_item_menu(focus),
            (StartKey::Rename, _) => self.rename_side_item(focus),
            _ => return None,
        })
    }

    /// F2 on a quick command's or a routine's item: its name field opens on
    /// it.
    fn rename_side_item(&mut self, control: Target) -> StartOutcome {
        match self.side_target(control) {
            Some(SideTarget::Command(target)) => {
                self.begin_rename(NameSubject::Side { target, control });
                StartOutcome::redraw(true)
            }
            _ => StartOutcome::unchanged(),
        }
    }

    /// A remove button's click: its item or its icon goes.
    pub(in crate::ui::start) fn activate_side_remove(&mut self, target: Target) -> StartOutcome {
        match target {
            Target::SideRemove(index) => self.send_side_edit(SideEdit::Remove { index }, None),
            Target::SideIconRemove(index, entry) => self.send_side_edit(SideEdit::RemoveIcon { index, entry }, None),
            _ => StartOutcome::unchanged(),
        }
    }
}
