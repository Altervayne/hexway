//! Home's keyboard: the arrows move between tiles by their places and cross
//! page edges, Home and End reach the first and last tile, PageUp and PageDown
//! flip pages, and Tab walks every control in reading order. Only a tile that
//! is drawn takes focus: one placed below the grid's last row is not on screen,
//! so neither the keys nor the pointer reach it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::activation::BAND_ACTIONS;
use super::geometry::StartGeometry;
use super::tiles::{is_shown, placements};
use super::{Start, StartKey, StartOutcome, Target};
use crate::config::StartItem;

impl Start {
    pub(super) fn home_key(&mut self, key: StartKey, shift: bool) -> StartOutcome {
        match key {
            StartKey::PageUp => self.flip_page(-1),
            StartKey::PageDown => self.flip_page(1),
            StartKey::Tab => self.tab(if shift { -1 } else { 1 }),
            StartKey::Enter => self.activate_focus(),
            StartKey::Home => {
                let first = (self.shown_tiles() > 0).then_some(0);
                self.focus_tile(first)
            }
            StartKey::End => self.focus_tile(self.shown_tiles().checked_sub(1)),
            StartKey::Up | StartKey::Down | StartKey::Left | StartKey::Right => self.arrow(key),
            _ => StartOutcome::unchanged(),
        }
    }

    pub(super) fn current_items(&self) -> &[StartItem] {
        self.layout
            .pages
            .get(self.page)
            .map_or(&[], |page| page.items.as_slice())
    }

    /// How many of the current page's tiles are drawn. The flow only moves
    /// forward, so they are the page's first ones.
    pub(super) fn shown_tiles(&self) -> usize {
        let Some(page) = self.layout.pages.get(self.page) else {
            return 0;
        };
        let body = StartGeometry::of(self.size).body;
        placements(page)
            .into_iter()
            .take_while(|placed| is_shown(*placed, body))
            .count()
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

    /// Move between tiles by their places; past the left or right edge, to the
    /// next page.
    fn arrow(&mut self, key: StartKey) -> StartOutcome {
        let Some(Target::Tile(current)) = self.focus else {
            return match key {
                StartKey::Down | StartKey::Right if self.shown_tiles() > 0 => {
                    self.focus_tile(Some(0))
                }
                _ => StartOutcome::unchanged(),
            };
        };
        let Some(page) = self.layout.pages.get(self.page) else {
            return StartOutcome::unchanged();
        };
        let placed = placements(page);
        let shown = self.shown_tiles();
        let center = |index: usize| {
            let p = placed[index];
            (
                p.column as f32 * 2.0 + p.columns as f32,
                p.row as f32 * 2.0 + p.rows as f32,
            )
        };
        let (x, y) = center(current);
        let best = (0..shown)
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
            .map(|(_, index)| index);
        match (best, key) {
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
        if matches!(self.focus, Some(Target::Tile(_))) {
            self.focus = Some(Target::Tile(0)).filter(|_| !self.current_items().is_empty());
        }
        self.hover = None;
        self.motion.page_flipped(forward);
        StartOutcome::redraw(true)
    }

    /// Every focusable control, in reading order.
    fn focus_order(&self) -> Vec<Target> {
        let mut order: Vec<Target> = (0..BAND_ACTIONS.len()).map(Target::Chip).collect();
        order.extend((0..self.shown_tiles()).map(Target::Tile));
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
        self.motion.page_changed_in_place();
        StartOutcome::redraw(true)
    }

    /// Activate the focused control.
    fn activate_focus(&mut self) -> StartOutcome {
        match self.focus {
            Some(target) => self.activate_target(target, Instant::now()),
            None => StartOutcome::unchanged(),
        }
    }
}
