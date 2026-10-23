//! The keys on a page with tab panels. Each stop the keys reach has its box:
//! a tile, a group, in edit mode a label and a panel itself, a panel's strip
//! as one stop (the shown tab's pill) and the shown tab's items, its labels
//! only in edit mode. The arrows go to the nearest stop by place, landing on
//! a panel's strip rather than inside it; on the strip Left and Right show
//! the tab beside the shown one, Down and Enter go into the tab, and Up
//! leaves the panel; Up from a tab's top row comes back to the strip.
//! Ctrl+Tab and Ctrl+Shift+Tab show the next and the last tab of the panel
//! the keys are in, or of the page's only panel. On a pill F2 renames the
//! tab, Alt+Shift with Left or Right moves it, and in edit mode Delete takes
//! it apart.

// -- Crate Imports --
use super::super::tiles::{is_shown, placements};
use super::super::{Start, StartAction, StartKey, StartModifiers, StartOutcome, Target};
use crate::config::{LayoutEdit, StartItem};
use crate::render::LogicalRect;
use crate::ui::start::edit::NameSubject;
use crate::ui::start::flow::Placed;

/// How far a stop's middle must lie along an arrow to be reached by it.
const ALONG: f32 = 4.0;

/// A stop the keys reach on the page: its target, the panel it is part of,
/// and its box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::start) struct Stop {
    pub(in crate::ui::start) target: Target,
    pub(in crate::ui::start) panel: Option<usize>,
    pub(in crate::ui::start) place: LogicalRect,
}

impl Stop {
    /// Whether it is a panel itself, which only Tab reaches.
    pub(in crate::ui::start) fn is_panel(&self) -> bool {
        matches!(self.target, Target::Tile(index) if self.panel == Some(index))
    }
}

/// The stop nearest `from` in the arrow's direction among `stops`.
fn nearest<'a>(from: &Stop, stops: impl Iterator<Item = &'a Stop>, key: StartKey) -> Option<&'a Stop> {
    let middle = |rect: LogicalRect| ((rect.left + rect.right) / 2.0, (rect.top + rect.bottom) / 2.0);
    let (x, y) = middle(from.place);
    stops
        .filter(|stop| stop.target != from.target)
        .filter_map(|stop| {
            let (other_x, other_y) = middle(stop.place);
            let (along, across) = match key {
                StartKey::Right => (other_x - x, other_y - y),
                StartKey::Left => (x - other_x, other_y - y),
                StartKey::Down => (other_y - y, other_x - x),
                _ => (y - other_y, other_x - x),
            };
            (along > ALONG).then_some((along + across.abs() * 2.0, stop))
        })
        .min_by(|first, second| first.0.total_cmp(&second.0))
        .map(|(_, stop)| stop)
}

impl Start {
    /// Every stop on the current page, in reading order.
    pub(in crate::ui::start) fn page_stops(&self) -> Vec<Stop> {
        let Some(page) = self.layout.pages.get(self.page) else {
            return Vec::new();
        };
        let body = self.geometry().body;
        let placed = placements(page);
        let mut stops = Vec::new();
        for index in self.drawn_tiles() {
            let place = placed[index].bounds(body.left, body.top);
            let Some(StartItem::Panel(panel)) = page.items.get(index) else {
                stops.push(Stop { target: Target::Tile(index), panel: None, place });
                continue;
            };
            let panel_stop = |target| Stop { target, panel: Some(index), place };
            if self.arrange.editing {
                stops.push(panel_stop(Target::Tile(index)));
            }
            let shown = self.shown_tab_of(panel);
            let pill = self.strip_of(index).and_then(|strip| strip.pill(shown));
            let band = Placed { rows: 1, ..placed[index] }.bounds(body.left, body.top);
            stops.push(Stop { place: pill.unwrap_or(band), ..panel_stop(Target::Pill(index, shown)) });
            let Some(tab) = panel.tabs.get(shown) else {
                continue;
            };
            // A label takes the focus only in edit mode, in a tab as on the page.
            let mut inner: Vec<usize> = (0..tab.cells.len().min(tab.items.len()))
                .filter(|at| self.arrange.editing || !matches!(tab.items[*at], StartItem::Label(_)))
                .collect();
            inner.sort_by_key(|at| (tab.cells[*at].row, tab.cells[*at].column));
            for at in inner {
                let cell = Placed { row: tab.cells[at].row + 1, ..Placed::from(tab.cells[at]) };
                let place = cell.bounds(place.left, place.top);
                if place.top < body.bottom && is_shown(placed[index], body) {
                    stops.push(Stop { place, ..panel_stop(Target::Inner(index, at)) });
                }
            }
        }
        stops
    }

    /// Focus `target`, repainting when it moved.
    pub(in crate::ui::start) fn focus_stop(&mut self, target: Option<Target>) -> StartOutcome {
        let changed = self.focus != target;
        self.focus = target;
        self.focus_arrived();
        if changed {
            self.motion.page_changed_in_place();
        }
        StartOutcome::redraw(changed)
    }

    /// Home and End: the first or the last stop the arrows reach.
    pub(in crate::ui::start) fn focus_end(&mut self, first: bool) -> StartOutcome {
        let stops: Vec<Target> = self
            .page_stops()
            .into_iter()
            .filter(|stop| !stop.is_panel())
            .map(|stop| stop.target)
            .collect();
        let target = if first { stops.first() } else { stops.last() };
        self.focus_stop(target.copied())
    }

    /// An arrow on the page, by place, with the strip's own rules; `None`
    /// when no stop lies that way.
    pub(in crate::ui::start) fn stop_arrow(&mut self, key: StartKey) -> Option<StartOutcome> {
        let stops = self.page_stops();
        let current = *stops.iter().find(|stop| Some(stop.target) == self.focus)?;
        let reached = |stop: &&Stop| !stop.is_panel();
        match (current.target, key) {
            (Target::Pill(index, tab), StartKey::Left | StartKey::Right) => {
                let next = if key == StartKey::Left { tab.checked_sub(1) } else { Some(tab + 1) };
                let next = next.filter(|next| self.panel_at(index).is_some_and(|panel| *next < panel.tabs.len()));
                Some(match next {
                    Some(next) => {
                        self.show_tab(index, next);
                        self.focus_stop(Some(Target::Pill(index, next)))
                    }
                    None => StartOutcome::unchanged(),
                })
            }
            (Target::Pill(index, _), StartKey::Down) => {
                let first = stops.iter().find(|stop| matches!(stop.target, Target::Inner(at, _) if at == index));
                Some(match first {
                    Some(first) => self.focus_stop(Some(first.target)),
                    None => StartOutcome::unchanged(),
                })
            }
            (Target::Pill(index, _), _) => {
                let outside = stops.iter().filter(reached).filter(|stop| stop.panel != Some(index));
                let found = nearest(&current, outside, key)?;
                Some(self.focus_stop(Some(found.target)))
            }
            (Target::Inner(index, _), StartKey::Up) => {
                let same = stops.iter().filter(|stop| matches!(stop.target, Target::Inner(at, _) if at == index));
                let target = match nearest(&current, same, key) {
                    Some(found) => found.target,
                    None => Target::Pill(index, self.shown_tab(index)?),
                };
                Some(self.focus_stop(Some(target)))
            }
            _ => {
                let found = nearest(&current, stops.iter().filter(reached), key)?;
                let target = match (found.target, found.panel) {
                    (Target::Inner(..), Some(panel)) if current.panel != Some(panel) => {
                        Target::Pill(panel, self.shown_tab(panel)?)
                    }
                    (target, _) => target,
                };
                Some(self.focus_stop(Some(target)))
            }
        }
    }

    /// Ctrl+Tab and Ctrl+Shift+Tab: the next or the last tab of the panel the
    /// keys are in, or of the page's only panel, round its ends.
    pub(in crate::ui::start) fn switch_tab_key(&mut self, step: isize) -> StartOutcome {
        let panels: Vec<usize> = (0..self.current_items().len()).filter(|index| self.panel_at(*index).is_some()).collect();
        let held = match self.focus {
            Some(Target::Pill(index, _) | Target::Inner(index, _)) => Some(index),
            Some(Target::Tile(index)) if self.panel_at(index).is_some() => Some(index),
            _ => None,
        };
        let Some(index) = held.or_else(|| (panels.len() == 1).then(|| panels[0])) else {
            return StartOutcome::unchanged();
        };
        let (Some(panel), Some(shown)) = (self.panel_at(index), self.shown_tab(index)) else {
            return StartOutcome::unchanged();
        };
        let count = panel.tabs.len() as isize;
        let next = (shown as isize + step).rem_euclid(count) as usize;
        let mut changed = self.show_tab(index, next);
        if matches!(self.focus, Some(Target::Pill(at, _) | Target::Inner(at, _)) if at == index) {
            changed |= self.focus != Some(Target::Pill(index, next));
            self.focus = Some(Target::Pill(index, next));
        }
        // A panel of one tab has none to show next: nothing changes.
        if changed {
            self.motion.page_changed_in_place();
        }
        StartOutcome::redraw(changed)
    }

    /// A pill focused when `edit` moves its tab keeps the focus at the
    /// tab's new place, from a key or a menu alike.
    pub(in crate::ui::start) fn follow_moved_tab(&mut self, edit: &LayoutEdit) {
        let LayoutEdit::MoveTab { tab, to } = edit else {
            return;
        };
        if tab.panel.page == self.page && self.focus == Some(Target::Pill(tab.panel.index, tab.index)) {
            self.focus = Some(Target::Pill(tab.panel.index, *to));
            self.motion.page_changed_in_place();
        }
    }

    /// A key on the pill of tab `tab` of the panel at `index`, or `None`
    /// when it is not one of the pill's own.
    pub(in crate::ui::start) fn pill_edit_key(
        &mut self,
        index: usize,
        tab: usize,
        key: StartKey,
        modifiers: StartModifiers,
    ) -> Option<StartOutcome> {
        let address = self.tab_address(index, tab)?;
        let sideways = matches!(key, StartKey::Left | StartKey::Right);
        match key {
            StartKey::Rename => {
                self.begin_rename(NameSubject::Tab(address));
                Some(StartOutcome::redraw(true))
            }
            _ if sideways && modifiers.alt && modifiers.shift => {
                if self.arrange.layout_locked && !self.arrange.editing {
                    return Some(StartOutcome::unchanged());
                }
                let count = self.panel_at(index)?.tabs.len();
                let to = if key == StartKey::Left { tab.checked_sub(1) } else { Some(tab + 1) };
                let Some(to) = to.filter(|to| *to < count) else {
                    return Some(StartOutcome::unchanged());
                };
                let edit = LayoutEdit::MoveTab { tab: address, to };
                self.follow_moved_tab(&edit);
                Some(StartOutcome::action(StartAction::Edit(edit)))
            }
            StartKey::Delete if self.arrange.editing => {
                Some(StartOutcome::action(StartAction::Edit(LayoutEdit::RemoveTab { tab: address })))
            }
            StartKey::Enter => self.stop_arrow(StartKey::Down),
            _ => None,
        }
    }
}
