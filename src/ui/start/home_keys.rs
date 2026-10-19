//! Home's keyboard: the arrows move between tiles by their places and cross
//! page edges, Home and End reach the first and last tile, PageUp and PageDown
//! flip pages, and Tab walks every control in reading order: the chips, the
//! tiles, the account, the page dots, the gear and power. An open folder
//! takes the arrows and Enter for its own tiles; All apps moves its selection.
//! The editing keys (`edit::edit_keys`) come first. Only a tile that is drawn
//! takes focus: one placed below the grid's last row is not on screen, so
//! neither the keys nor the pointer reach it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::geometry::StartGeometry;
use super::tiles::{is_shown, placements};
use super::{Start, StartAction, StartKey, StartModifiers, StartOutcome, StartRun, Target};
use crate::config::StartItem;

impl Start {
    pub(super) fn home_key(&mut self, key: StartKey, modifiers: StartModifiers) -> StartOutcome {
        if self.arrange.all_apps.is_some() {
            return self.all_apps_key(key);
        }
        if let Some(outcome) = self.account_key(key).or_else(|| self.edit_key(key, modifiers)) {
            return outcome;
        }
        if self.arrange.folder.is_some() {
            return self.folder_key(key);
        }
        match key {
            StartKey::PageUp => self.flip_page(-1),
            StartKey::PageDown => self.flip_page(1),
            StartKey::Tab => self.tab(if modifiers.shift { -1 } else { 1 }),
            StartKey::Enter => self.activate_focus(),
            StartKey::Home => self.focus_tile(self.drawn_tiles().first().copied()),
            StartKey::End => self.focus_tile(self.drawn_tiles().last().copied()),
            StartKey::Up | StartKey::Down | StartKey::Left | StartKey::Right => self.arrow(key),
            _ => StartOutcome::unchanged(),
        }
    }

    fn folder_key(&mut self, key: StartKey) -> StartOutcome {
        let row = Start::folder_row_step();
        match key {
            StartKey::Left => self.folder_arrow(-1),
            StartKey::Right => self.folder_arrow(1),
            StartKey::Up => self.folder_arrow(-row),
            StartKey::Down => self.folder_arrow(row),
            StartKey::Enter => self.activate_focus(),
            _ => StartOutcome::unchanged(),
        }
    }

    fn all_apps_key(&mut self, key: StartKey) -> StartOutcome {
        match key {
            StartKey::Up => self.move_app_selection(-1),
            StartKey::Down => self.move_app_selection(1),
            StartKey::PageUp => self.move_app_selection(-10),
            StartKey::PageDown => self.move_app_selection(10),
            StartKey::Home => self.move_app_selection(isize::MIN / 2),
            StartKey::End => self.move_app_selection(isize::MAX / 2),
            StartKey::Enter => match self.selected_app() {
                Some(app) => StartOutcome::action(StartAction::Run(StartRun::Open {
                    target: app.target(),
                    label: app.name.clone(),
                    record: None,
                })),
                None => StartOutcome::unchanged(),
            },
            StartKey::ContextMenu => match self.arrange.all_apps.and_then(|view| view.selected) {
                Some(index) => {
                    let anchor = self
                        .app_line_places()
                        .into_iter()
                        .find(|(line, _)| *line == super::all_apps::AppLine::App(index))
                        .map_or(
                            crate::render::LogicalPoint { x: 300.0, y: 300.0 },
                            |(_, rect)| crate::render::LogicalPoint {
                                x: rect.left + 200.0,
                                y: (rect.top + rect.bottom) / 2.0,
                            },
                        );
                    self.open_menu_on(Some(Target::AppRow(index)), anchor)
                }
                None => StartOutcome::unchanged(),
            },
            StartKey::Undo => StartOutcome::action(StartAction::Undo),
            StartKey::Redo => StartOutcome::action(StartAction::Redo),
            _ => StartOutcome::unchanged(),
        }
    }

    pub(super) fn current_items(&self) -> &[StartItem] {
        self.layout
            .pages
            .get(self.page)
            .map_or(&[], |page| page.items.as_slice())
    }

    /// The cell each of the current page's items sits at.
    pub(super) fn current_cells(&self) -> &[crate::config::CellPlacement] {
        self.layout
            .pages
            .get(self.page)
            .map_or(&[], |page| page.cells.as_slice())
    }

    /// The current page's drawn tiles and groups, by index, in reading order:
    /// row by row, wherever their records list them. Only these take the
    /// focus; a label does only in edit mode, to be moved, sized or retexted.
    pub(super) fn drawn_tiles(&self) -> Vec<usize> {
        let Some(page) = self.layout.pages.get(self.page) else {
            return Vec::new();
        };
        let body = StartGeometry::of(self.size).body;
        let placed = placements(page);
        let editing = self.arrange.editing;
        let mut drawn: Vec<usize> = (0..placed.len())
            .filter(|index| is_shown(placed[*index], body))
            .filter(|index| editing || !matches!(page.items.get(*index), Some(StartItem::Label(_))))
            .collect();
        drawn.sort_by_key(|index| (placed[*index].row, placed[*index].column));
        drawn
    }

    /// Out of edit mode a label takes no focus: a focused one hands it to the
    /// nearest tile drawn, or to nothing.
    pub(super) fn focus_off_label(&mut self) {
        let Some(Target::Tile(index)) = self.focus else {
            return;
        };
        if !matches!(self.current_items().get(index), Some(StartItem::Label(_))) {
            return;
        }
        let cells = self.current_cells();
        let centre = |at: usize| {
            cells.get(at).map_or((0, 0), |cell| {
                (i64::from(cell.column * 2 + cell.columns), i64::from(cell.row * 2 + cell.rows))
            })
        };
        let (column, row) = centre(index);
        let nearest = self
            .drawn_tiles()
            .into_iter()
            .min_by_key(|at| {
                let (other_column, other_row) = centre(*at);
                (other_column - column).pow(2) + (other_row - row).pow(2)
            });
        self.focus = nearest.map(Target::Tile);
    }

    fn focus_tile(&mut self, index: Option<usize>) -> StartOutcome {
        let target = index.map(Target::Tile);
        let changed = self.focus != target;
        self.focus = target;
        if changed {
            self.motion.page_changed_in_place();
        }
        StartOutcome::redraw(changed)
    }

    /// The shown tile nearest `current` in the arrow's direction.
    pub(super) fn neighbour(&self, current: usize, key: StartKey) -> Option<usize> {
        let page = self.layout.pages.get(self.page)?;
        let placed = placements(page);
        let drawn = self.drawn_tiles();
        let center = |index: usize| {
            let p = placed[index];
            (
                p.column as f32 * 2.0 + p.columns as f32,
                p.row as f32 * 2.0 + p.rows as f32,
            )
        };
        let (x, y) = center(current);
        drawn
            .into_iter()
            .filter(|index| *index != current)
            .filter_map(|index| {
                let (cx, cy) = center(index);
                let (along, across) = match key {
                    StartKey::Right => (cx - x, cy - y),
                    StartKey::Left => (x - cx, cy - y),
                    StartKey::Down => (cy - y, cx - x),
                    _ => (y - cy, cx - x),
                };
                (along > 0.0).then_some((along + across.abs() * 2.0, index))
            })
            .min_by(|first, second| first.0.total_cmp(&second.0))
            .map(|(_, index)| index)
    }

    /// Move between tiles by their places; past the left or right edge, to the
    /// next page.
    fn arrow(&mut self, key: StartKey) -> StartOutcome {
        let Some(Target::Tile(current)) = self.focus else {
            return match key {
                StartKey::Down | StartKey::Right => match self.drawn_tiles().first() {
                    Some(first) => self.focus_tile(Some(*first)),
                    None => StartOutcome::unchanged(),
                },
                _ => StartOutcome::unchanged(),
            };
        };
        match (self.neighbour(current, key), key) {
            (Some(index), _) => self.focus_tile(Some(index)),
            (None, StartKey::Right) => self.flip_page(1),
            (None, StartKey::Left) => self.flip_page(-1),
            (None, StartKey::Up) => self.focus_tile(None),
            _ => StartOutcome::unchanged(),
        }
    }

    /// Go `step` pages over, if there is such a page.
    pub(super) fn flip_page(&mut self, step: isize) -> StartOutcome {
        let target = self.page as isize + step;
        if target < 0 || target >= self.page_count() as isize {
            return StartOutcome::unchanged();
        }
        self.go_to_page(target as usize)
    }

    pub(super) fn go_to_page(&mut self, page: usize) -> StartOutcome {
        if page == self.page || page >= self.page_count() {
            return StartOutcome::unchanged();
        }
        let forward = page > self.page;
        self.page = page;
        if matches!(self.focus, Some(Target::Tile(_) | Target::FolderItem(_))) {
            self.focus = self.drawn_tiles().first().map(|first| Target::Tile(*first));
        }
        self.hover = None;
        self.arrange.folder = None;
        self.arrange.selection.clear();
        self.motion.page_flipped(forward);
        StartOutcome::redraw(true)
    }

    /// Every focusable control, in reading order.
    fn focus_order(&self) -> Vec<Target> {
        let mut order: Vec<Target> = (0..self.band_shown()).map(Target::Chip).collect();
        if self.band_shown() < self.band_chips().len() {
            order.push(Target::ChipMore);
        }
        order.extend(self.drawn_tiles().into_iter().map(Target::Tile));
        order.push(Target::Account);
        if self.page_count() > 1 {
            order.extend((0..self.page_count()).map(Target::PageDot));
        }
        order.extend([Target::Gear, Target::Power]);
        order
    }

    fn tab(&mut self, step: isize) -> StartOutcome {
        let order = self.focus_order();
        let current = self
            .focus
            .and_then(|focus| order.iter().position(|target| *target == focus));
        let next = match current {
            None if step > 0 => Some(0),
            None => order.len().checked_sub(1),
            Some(index) => {
                let next = index as isize + step;
                (next >= 0 && (next as usize) < order.len()).then_some(next as usize)
            }
        };
        self.focus = next.map(|index| order[index]);
        self.focus_arrived(self.focus);
        self.motion.page_changed_in_place();
        StartOutcome::redraw(true)
    }

    /// Activate the focused control.
    fn activate_focus(&mut self) -> StartOutcome {
        match self.focus {
            Some(Target::Tile(index)) if !self.drawn_tiles().contains(&index) => {
                StartOutcome::unchanged()
            }
            Some(target) => self.activate_target(target, Instant::now()),
            None => StartOutcome::unchanged(),
        }
    }
}
