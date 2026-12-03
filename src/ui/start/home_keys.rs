//! Home's keyboard: the arrows move between tiles by their places, cross
//! page edges and the seam to the side panel (`side_keys`), Home and End
//! reach the first and last tile, PageUp and PageDown flip pages, and Tab
//! walks every control in reading order: the account when it sits in the
//! search row, the tiles (a tab panel's strip and its shown tab's items among
//! them), the page bar, then the side panel's account, items, Gear and Power. An open folder
//! takes the arrows and Enter for its own tiles; All apps moves its selection.
//! The editing keys (`edit::edit_keys`) come first. Only a tile that is drawn
//! takes focus: one placed below the grid's last row is not on screen, so
//! neither the keys nor the pointer reach it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::tiles::{is_shown, placements};
use super::{Start, StartAction, StartKey, StartModifiers, StartOutcome, StartRun, Target};
use crate::config::{AccountLayout, StartItem};

impl Start {
    pub(super) fn home_key(&mut self, key: StartKey, modifiers: StartModifiers) -> StartOutcome {
        if self.arrange.all_apps.is_some() {
            return self.all_apps_key(key);
        }
        if let Some(outcome) = self.side_edit_key(key, modifiers).or_else(|| self.edit_key(key, modifiers)) {
            return outcome;
        }
        if self.arrange.folder.is_some() {
            return self.folder_key(key);
        }
        match key {
            StartKey::PageUp => self.flip_page(-1),
            StartKey::PageDown => self.flip_page(1),
            StartKey::Tab if modifiers.control => self.switch_tab_key(if modifiers.shift { -1 } else { 1 }),
            StartKey::Tab => self.tab(if modifiers.shift { -1 } else { 1 }),
            StartKey::Enter => self.activate_focus(),
            StartKey::Home => self.focus_end(true),
            StartKey::End => self.focus_end(false),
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
        let body = self.geometry().body;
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
    /// nearest tile drawn, or to nothing; one in a tab to its panel's strip.
    pub(super) fn focus_off_label(&mut self) {
        if let Some(Target::Inner(index, inner)) = self.focus {
            if matches!(self.inner_items(index).0.get(inner), Some(StartItem::Label(_))) {
                self.focus = self.shown_tab(index).map(|tab| Target::Pill(index, tab));
            }
            return;
        }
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

    /// Move between tiles by their places, a tab panel's strip and items
    /// among them (`tab_panel::tab_keys`); past the left or right edge, to
    /// the next page.
    fn arrow(&mut self, key: StartKey) -> StartOutcome {
        if let Some(outcome) = self.side_arrow(key).or_else(|| self.page_bar_arrow(key)) {
            return outcome;
        }
        let on_page = matches!(self.focus, Some(Target::Tile(_) | Target::Pill(..) | Target::Inner(..)));
        if !on_page {
            return match key {
                StartKey::Down | StartKey::Right => self.focus_end(true),
                _ => StartOutcome::unchanged(),
            };
        }
        if let Some(outcome) = self.stop_arrow(key) {
            return outcome;
        }
        // At the grid's edge, the arrow toward the side panel crosses to it.
        let from = self.page_stops().into_iter().find(|stop| Some(stop.target) == self.focus);
        match (key, from) {
            (key, Some(from)) if key == self.toward_side() => self.cross_to_side(from.place),
            (StartKey::Right, _) => self.flip_page(1),
            (StartKey::Left, _) => self.flip_page(-1),
            (StartKey::Up, _) => self.focus_tile(None),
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
        if matches!(self.focus, Some(Target::Tile(_) | Target::FolderItem(_) | Target::Pill(..) | Target::Inner(..))) {
            self.focus = self.page_stops().first().map(|first| first.target);
        }
        self.hover = None;
        self.arrange.folder = None;
        self.arrange.selection.clear();
        self.motion.page_flipped(forward);
        StartOutcome::redraw(true)
    }

    /// Every focusable control, in reading order, the same whichever side the
    /// panel is on: the page's stops, the page bar (one stop, the current
    /// page's), then the side panel top to bottom.
    pub(super) fn focus_order(&self) -> Vec<Target> {
        let mut order: Vec<Target> = self.page_stops().into_iter().map(|stop| stop.target).collect();
        // The account in the search row is the first stop after the query.
        if self.account.layout == AccountLayout::InSearch {
            order.insert(0, Target::Account);
        }
        if self.page_count() > 1 {
            order.push(Target::PageDot(self.page));
        }
        order.extend(self.side_stops());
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
        self.focus_arrived();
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
