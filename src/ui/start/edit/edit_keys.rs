//! Editing from the keyboard, through the same edits the pointer makes:
//! Alt+Shift with an arrow moves the focused tile one place (across the page
//! edges; inside its tab for one in a tab), F2 renames it, Shift+F10 or the
//! menu key opens its menu, and Ctrl+Z and Ctrl+Y walk the history. Only in
//! edit mode does Delete unpin it (a group asks first), Ctrl+Plus and
//! Ctrl+Minus step its size, Ctrl+Shift with an arrow size a group, a label
//! or a tab panel by a cell, Ctrl+Space pick it, and Ctrl+Shift+PageUp and
//! PageDown move the page; out of it, the menu does those. A tab's pill
//! takes its own keys first. The name field takes its keys while it is
//! open.

// -- Crate Imports --
use super::super::drag::Spot;
use super::super::start_menu_copy::UNPIN_FOLDER;
use super::super::{Start, StartAction, StartKey, StartModifiers, StartOutcome, Target};
use super::NameSubject;
use super::group_menus::preset_step;
use crate::config::{
    Footprint, GROUP_FOOTPRINTS, LABEL_FOOTPRINTS, LayoutEdit, PANEL_FOOTPRINTS, StartItem,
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
            StartKey::Enter if self.refuse_empty_record_name() => StartOutcome::redraw(true),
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
        if let Some(Target::Pill(index, tab)) = self.focus {
            if let Some(outcome) = self.pill_edit_key(index, tab, key, modifiers) {
                return Some(outcome);
            }
        }
        let focused = self.focus.and_then(Target::spot);
        let outcome = match key {
            StartKey::Undo => StartOutcome::action(StartAction::Undo),
            StartKey::Redo => StartOutcome::action(StartAction::Redo),
            _ if arrow && modifiers.control && modifiers.shift && self.arrange.editing => {
                self.grow_focused(focused?, key)?
            }
            _ if arrow && modifiers.alt && modifiers.shift => {
                let label = matches!(self.spot_item(focused?), Some(StartItem::Label(_)));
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
                    Some(Target::Tile(index)) if self.panel_at(index).is_some() => {
                        NameSubject::Tab(self.tab_address(index, self.shown_tab(index)?)?)
                    }
                    Some(Target::Tile(_) | Target::Inner(..)) => NameSubject::Item(self.spot_address(focused?)?),
                    Some(Target::FolderItem(inner)) => NameSubject::Item(self.open_folder_address(Some(inner))?),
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
                let spot = focused?;
                let item = self.spot_item(spot)?;
                let size = match item {
                    StartItem::Label(_) | StartItem::Panel(_) => return Some(StartOutcome::unchanged()),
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
                    item: self.spot_address(spot)?,
                    size,
                };
                StartOutcome::action(StartAction::Edit(edit))
            }
            StartKey::Select if self.arrange.editing => {
                // Picks are the page's own tiles.
                let index = focused.filter(|spot| spot.inner.is_none())?.index;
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

    /// Move the item at `spot` by its own footprint, pushing the items it
    /// covers as a drop does, or swapping them into the place it left; on
    /// the page, Left and Right past the grid's edge carry it to the next
    /// page's edge, at the same row. At a tab's edges, the top or the
    /// bottom it stays.
    fn move_focused(&mut self, spot: Spot, key: StartKey) -> Option<StartOutcome> {
        let item = self.spot_address(spot)?;
        let cell = self.spot_cell(spot)?;
        let grid = self.spot_grid(spot);
        let (column, row, columns, rows) = (cell.column, cell.row, cell.columns, cell.rows);
        let last_column = grid.columns.saturating_sub(columns);
        let last_row = grid.rows.saturating_sub(rows);
        let (page, anchor) = match key {
            StartKey::Right if column < last_column => {
                (self.page, ((column + columns).min(last_column), row))
            }
            StartKey::Right if spot.inner.is_none() => (self.page + 1, (0, row)),
            StartKey::Left if column > 0 => (self.page, (column.saturating_sub(columns), row)),
            StartKey::Left if spot.inner.is_none() => (self.page.checked_sub(1)?, (last_column, row)),
            StartKey::Down if row < last_row => (self.page, (column, (row + rows).min(last_row))),
            StartKey::Up if row > 0 => (self.page, (column, row.saturating_sub(rows))),
            _ => return Some(StartOutcome::unchanged()),
        };
        let edit = match spot.inner {
            Some(_) => LayoutEdit::PlaceInTab {
                tab: self.tab_address(spot.index, self.shown_tab(spot.index)?)?,
                item,
                cell: Some(anchor),
            },
            None => LayoutEdit::Place {
                item,
                page,
                cell: Some(anchor),
            },
        };
        Some(StartOutcome::action(StartAction::Edit(edit)))
    }

    /// Grow or shrink the group, label or tab panel at `spot` by a cell:
    /// Right and Left widen and narrow it, Down and Up add and take a row,
    /// its top-left corner kept. A tile keeps its four sizes.
    fn grow_focused(&mut self, spot: Spot, key: StartKey) -> Option<StartOutcome> {
        let item = self.spot_item(spot)?;
        let bounds = match item {
            StartItem::Folder { .. } => GROUP_FOOTPRINTS,
            StartItem::Label(_) => LABEL_FOOTPRINTS,
            StartItem::Panel(_) => PANEL_FOOTPRINTS,
            StartItem::Tile(_) => return Some(StartOutcome::unchanged()),
        };
        let grid = self.spot_grid(spot);
        let cell = self.spot_cell(spot)?;
        let (mut columns, mut rows) = (cell.columns as i64, cell.rows as i64);
        match key {
            StartKey::Right => columns += 1,
            StartKey::Left => columns -= 1,
            StartKey::Down => rows += 1,
            _ => rows -= 1,
        }
        let fits = columns >= i64::from(bounds.minimum.columns)
            && rows >= i64::from(bounds.minimum.rows)
            && cell.column as i64 + columns <= i64::from(grid.columns)
            && cell.row as i64 + rows <= i64::from(grid.rows);
        if !fits {
            return Some(StartOutcome::unchanged());
        }
        let edit = LayoutEdit::Resize {
            item: self.spot_address(spot)?,
            size: Footprint::new(columns as u32, rows as u32),
        };
        Some(StartOutcome::action(StartAction::Edit(edit)))
    }

    /// Unpin the item at `spot`; a group holding tiles opens its menu with
    /// the confirm, an empty one goes at once, and a tab panel goes with
    /// its items back on the page.
    fn delete_focused(&mut self, spot: Spot) -> Option<StartOutcome> {
        let item = self.spot_item(spot)?;
        if matches!(item, StartItem::Folder { tiles, .. } if !tiles.is_empty()) {
            let anchor = self.spot_place(spot).map(|rect| LogicalPoint {
                x: (rect.left + rect.right) / 2.0,
                y: (rect.top + rect.bottom) / 2.0,
            })?;
            self.open_menu_on(Some(spot.target()), anchor);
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
            item: self.spot_address(spot)?,
        };
        Some(StartOutcome::action(StartAction::Edit(edit)))
    }

    /// Whether a rename names a `config.ini` launcher's tile.
    fn is_locked(&self, subject: &NameSubject) -> bool {
        let NameSubject::Item(address) = subject else {
            return false;
        };
        match (self.addressed_item(address), address.folder_index) {
            (Some(StartItem::Tile(tile)), None) => tile.locked,
            (Some(StartItem::Folder { tiles, .. }), Some(inner)) => {
                tiles.get(inner).is_some_and(|tile| tile.locked)
            }
            _ => false,
        }
    }
}
