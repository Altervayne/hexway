//! Editing from the keyboard, through the same edits the pointer makes:
//! Alt+Shift with an arrow moves the focused tile one place (across the page
//! edges), F2 renames it, Shift+F10 or the menu key opens its menu, and Ctrl+Z
//! and Ctrl+Y walk the history. Only in edit mode does Delete unpin it (a
//! group asks first), Ctrl+Plus and Ctrl+Minus step its size, Ctrl+Shift with
//! an arrow size a group or a label by a cell, Ctrl+Space pick it, and
//! Ctrl+Shift+PageUp and PageDown move the page; out of it, the menu does
//! those. The name field takes its keys while it is open.

// -- Crate Imports --
use super::super::start_menu_copy::UNPIN_FOLDER;
use super::super::{Start, StartAction, StartKey, StartModifiers, StartOutcome, Target};
use super::NameSubject;
use super::group_menus::preset_step;
use crate::config::{
    Footprint, GRID_COLUMNS, GRID_ROWS, GROUP_FOOTPRINTS, LABEL_FOOTPRINTS, LayoutEdit, StartItem,
};
use crate::render::LogicalPoint;

impl Start {
    /// A character typed into the name field.
    pub(in crate::ui::start) fn name_character(&mut self, character: char) -> StartOutcome {
        let changed = self.type_into_name(&character.to_string());
        StartOutcome::redraw(changed)
    }

    /// A command key while the name field is open.
    pub(in crate::ui::start) fn name_key(&mut self, key: StartKey, modifiers: StartModifiers) -> StartOutcome {
        match key {
            StartKey::Enter => {
                let kept = self.commit_name();
                self.motion.page_changed_in_place();
                match kept {
                    Some(action) => StartOutcome::action(action),
                    None => StartOutcome::redraw(true),
                }
            }
            StartKey::Escape => {
                self.close_name_field();
                StartOutcome::redraw(true)
            }
            StartKey::Tab if self.editing_account_name() => self.tab_out_of_account_name(),
            _ => self.name_command(key, modifiers),
        }
    }

    /// A key on Home that edits, or `None` when it is not one.
    pub(in crate::ui::start) fn edit_key(
        &mut self,
        key: StartKey,
        modifiers: StartModifiers,
    ) -> Option<StartOutcome> {
        let arrow = matches!(
            key,
            StartKey::Left | StartKey::Right | StartKey::Up | StartKey::Down
        );
        let focused = match self.focus {
            Some(Target::Tile(index)) => Some(index),
            _ => None,
        };
        let outcome = match key {
            StartKey::Undo => StartOutcome::action(StartAction::Undo),
            StartKey::Redo => StartOutcome::action(StartAction::Redo),
            _ if arrow && modifiers.control && modifiers.shift && self.arrange.editing => {
                self.grow_focused(focused?, key)?
            }
            _ if arrow && modifiers.alt && modifiers.shift => {
                let label = matches!(self.current_items().get(focused?), Some(StartItem::Label(_)));
                if (self.arrange.layout_locked || label) && !self.arrange.editing {
                    return Some(StartOutcome::unchanged());
                }
                self.move_focused(focused?, key)?
            }
            StartKey::PageUp | StartKey::PageDown if modifiers.control && modifiers.shift => {
                if !self.arrange.editing {
                    return None;
                }
                let from = self.page_address()?;
                let to = if key == StartKey::PageUp {
                    self.page.checked_sub(1)?
                } else {
                    self.page + 1
                };
                StartOutcome::action(StartAction::Edit(LayoutEdit::MovePage { from, to }))
            }
            StartKey::Delete if self.arrange.editing => self.delete_focused(focused?)?,
            StartKey::Rename => {
                let subject = match self.focus {
                    Some(Target::Tile(index)) => NameSubject::Item(self.address_of(index, None)?),
                    Some(Target::FolderItem(inner)) => {
                        NameSubject::Item(self.address_of(self.arrange.folder?.index, Some(inner))?)
                    }
                    _ if self.arrange.editing => NameSubject::Page(self.page_address()?),
                    _ => return None,
                };
                if self.is_locked(&subject) {
                    return Some(StartOutcome::unchanged());
                }
                self.begin_rename(subject);
                StartOutcome::redraw(true)
            }
            StartKey::Bigger | StartKey::Smaller if self.arrange.editing => {
                let index = focused?;
                let item = self.current_items().get(index)?;
                let size = match item {
                    StartItem::Label(_) => return Some(StartOutcome::unchanged()),
                    StartItem::Folder { .. } => match preset_step(item.footprint(), key == StartKey::Bigger) {
                        Some(size) => size,
                        None => return Some(StartOutcome::unchanged()),
                    },
                    StartItem::Tile(_) => item.size().stepped(if key == StartKey::Bigger { 1 } else { -1 }).footprint(),
                };
                if size == item.footprint() {
                    return Some(StartOutcome::unchanged());
                }
                let edit = LayoutEdit::Resize {
                    item: self.address_of(index, None)?,
                    size,
                };
                StartOutcome::action(StartAction::Edit(edit))
            }
            StartKey::Select if self.arrange.editing => {
                let index = focused?;
                match self
                    .arrange
                    .selection
                    .iter()
                    .position(|picked| *picked == index)
                {
                    Some(at) => {
                        self.arrange.selection.remove(at);
                    }
                    None => self.arrange.selection.push(index),
                }
                self.motion.page_changed_in_place();
                StartOutcome::redraw(true)
            }
            StartKey::ContextMenu => {
                let target = self.focus;
                let anchor = target
                    .and_then(|target| self.hits.iter().find(|(_, hit)| *hit == target))
                    .map_or(
                        LogicalPoint {
                            x: self.size.width / 2.0,
                            y: self.size.height / 2.0,
                        },
                        |(bounds, _)| LogicalPoint {
                            x: (bounds.left + bounds.right) / 2.0,
                            y: (bounds.top + bounds.bottom) / 2.0,
                        },
                    );
                self.open_menu_on(target.or(Some(Target::Grid)), anchor)
            }
            _ => return None,
        };
        Some(outcome)
    }

    /// Move the tile at `index` by its own footprint, pushing the tiles it
    /// covers as a drop does, or swapping them into the place it left; Left
    /// and Right past the grid's edge carry it to the next page's edge, at
    /// the same row. At the top or the bottom it stays.
    fn move_focused(&mut self, index: usize, key: StartKey) -> Option<StartOutcome> {
        let item = self.address_of(index, None)?;
        let cell = *self.current_cells().get(index)?;
        let (column, row, columns, rows) = (cell.column, cell.row, cell.columns, cell.rows);
        let last_column = GRID_COLUMNS.saturating_sub(columns);
        let last_row = GRID_ROWS.saturating_sub(rows);
        let (page, anchor) = match key {
            StartKey::Right if column < last_column => {
                (self.page, ((column + columns).min(last_column), row))
            }
            StartKey::Right => (self.page + 1, (0, row)),
            StartKey::Left if column > 0 => (self.page, (column.saturating_sub(columns), row)),
            StartKey::Left => (self.page.checked_sub(1)?, (last_column, row)),
            StartKey::Down if row < last_row => (self.page, (column, (row + rows).min(last_row))),
            StartKey::Up if row > 0 => (self.page, (column, row.saturating_sub(rows))),
            _ => return Some(StartOutcome::unchanged()),
        };
        Some(StartOutcome::action(StartAction::Edit(LayoutEdit::Place {
            item,
            page,
            cell: Some(anchor),
        })))
    }

    /// Grow or shrink the group or label at `index` by a cell: Right and Left
    /// widen and narrow it, Down and Up add and take a row, its top-left
    /// corner kept. A tile keeps its four sizes.
    fn grow_focused(&mut self, index: usize, key: StartKey) -> Option<StartOutcome> {
        let item = self.current_items().get(index)?;
        let bounds = match item {
            StartItem::Folder { .. } => GROUP_FOOTPRINTS,
            StartItem::Label(_) => LABEL_FOOTPRINTS,
            StartItem::Tile(_) => return Some(StartOutcome::unchanged()),
        };
        let cell = *self.current_cells().get(index)?;
        let (mut columns, mut rows) = (cell.columns as i64, cell.rows as i64);
        match key {
            StartKey::Right => columns += 1,
            StartKey::Left => columns -= 1,
            StartKey::Down => rows += 1,
            _ => rows -= 1,
        }
        let fits = columns >= i64::from(bounds.minimum.columns)
            && rows >= i64::from(bounds.minimum.rows)
            && cell.column as i64 + columns <= i64::from(GRID_COLUMNS)
            && cell.row as i64 + rows <= i64::from(GRID_ROWS);
        if !fits {
            return Some(StartOutcome::unchanged());
        }
        let edit = LayoutEdit::Resize {
            item: self.address_of(index, None)?,
            size: Footprint::new(columns as u32, rows as u32),
        };
        Some(StartOutcome::action(StartAction::Edit(edit)))
    }

    /// Unpin the tile at `index`; a group holding tiles opens its menu with
    /// the confirm, an empty one goes at once.
    fn delete_focused(&mut self, index: usize) -> Option<StartOutcome> {
        let item = self.current_items().get(index)?;
        if matches!(item, StartItem::Folder { tiles, .. } if !tiles.is_empty()) {
            let anchor = self
                .item_places()
                .into_iter()
                .find(|(found, _)| *found == index)
                .map(|(_, rect)| LogicalPoint {
                    x: (rect.left + rect.right) / 2.0,
                    y: (rect.top + rect.bottom) / 2.0,
                })?;
            self.open_menu_on(Some(Target::Tile(index)), anchor);
            let unpin = self
                .arrange
                .menu
                .as_ref()?
                .rows
                .iter()
                .position(|row| row.label == self.text(UNPIN_FOLDER))?;
            if let Some(menu) = self.arrange.menu.as_mut() {
                menu.selected = Some(unpin);
            }
            return Some(self.activate_menu_row(unpin, std::time::Instant::now()));
        }
        if matches!(item, StartItem::Tile(tile) if tile.locked) {
            return Some(StartOutcome::unchanged());
        }
        let edit = LayoutEdit::Remove {
            item: self.address_of(index, None)?,
        };
        Some(StartOutcome::action(StartAction::Edit(edit)))
    }

    /// Whether a rename names a `config.ini` launcher's tile.
    fn is_locked(&self, subject: &NameSubject) -> bool {
        let NameSubject::Item(address) = subject else {
            return false;
        };
        match (
            self.current_items().get(address.index),
            address.folder_index,
        ) {
            (Some(StartItem::Tile(tile)), None) => tile.locked,
            (Some(StartItem::Folder { tiles, .. }), Some(inner)) => {
                tiles.get(inner).is_some_and(|tile| tile.locked)
            }
            _ => false,
        }
    }
}
