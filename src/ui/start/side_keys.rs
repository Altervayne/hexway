//! The side panel's and the page bar's keyboard. The panel's stops, top to
//! bottom: the account (first in the head; on the foot line, just before
//! Gear; none when it sits in the search row), each action, each icon row as
//! one stop (Left and Right walk its icons), "+N", then Gear and Power on one
//! line, with edit mode's dividers, empty rows and "+ Add" among them. Up and Down
//! walk them; the arrow toward the grid crosses the seam to the tile nearest
//! that line, as the arrow toward the panel from the grid's edge lands on
//! the stop nearest the row it left. The page bar is one stop, the current
//! page's: Left and Right turn the pages.

// -- Crate Imports --
use super::commands::SideSlot;
use super::side_panel::{
    ACTION_HEIGHT, ADD_LEFT, ADD_RIGHT, BUTTON, GEAR_LEFT, INNER_LEFT, INNER_RIGHT, POWER_LEFT, icon_cell,
};
use super::{Start, StartKey, StartOutcome, Target};
use crate::config::{AccountLayout, PanelSide};
use crate::render::LogicalRect;

/// Where the account's stop falls among the panel's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AccountStop {
    /// First: the account sits in the head.
    Head,
    /// After the items, before Gear: the account is on the foot line.
    Foot,
    /// Not in the panel: the account is in the search row.
    Search,
}

/// The place of the account's stop for `layout`.
pub(super) fn account_stop(layout: AccountLayout) -> AccountStop {
    match layout {
        AccountLayout::Footer => AccountStop::Foot,
        AccountLayout::InSearch => AccountStop::Search,
        _ => AccountStop::Head,
    }
}

impl Start {
    /// Whether the account sits on the foot line: the footer layout, outside
    /// edit mode, which keeps the foot it always had.
    pub(super) fn foot_account(&self) -> bool {
        account_stop(self.account_head().layout) == AccountStop::Foot && !self.arrange.editing
    }

    /// The lefts of Gear and Power in Start's DIPs: beside the account on the
    /// foot line, else on the panel's first two columns.
    pub(super) fn foot_lefts(&self) -> (f32, f32) {
        if self.foot_account() {
            let head = self.account_head();
            return (head.gear_left, head.power_left);
        }
        let left = self.geometry().side.left;
        (left + GEAR_LEFT, left + POWER_LEFT)
    }

    /// The panel's stops, top to bottom; an icon row is one, its first icon.
    /// In edit mode a divider and an empty icon row are stops too, and
    /// "+ Add" follows Power on the foot line.
    pub(super) fn side_stops(&self) -> Vec<Target> {
        let layout = self.side_layout();
        let editing = self.side_editable();
        let account = account_stop(self.account_head().layout);
        let mut stops = Vec::new();
        if account == AccountStop::Head {
            stops.push(Target::Account);
        }
        for place in &layout.slots {
            match self.runs.commands.side.get(place.index) {
                Some(SideSlot::Action(_)) => stops.push(Target::SideItem(place.index)),
                Some(SideSlot::Icons(entries)) if !entries.is_empty() => stops.push(Target::SideIcon(place.index, 0)),
                Some(_) if editing => stops.push(Target::SideItem(place.index)),
                _ => {}
            }
        }
        if layout.more.is_some() {
            stops.push(Target::SideMore);
        }
        if account == AccountStop::Foot && self.foot_account() {
            stops.push(Target::Account);
        }
        stops.extend([Target::Gear, Target::Power]);
        if editing {
            stops.push(Target::SideAdd);
        }
        stops
    }

    /// Where a panel stop sits, in Start's DIPs.
    pub(super) fn side_place(&self, target: Target) -> Option<LogicalRect> {
        let left = self.geometry().side.left;
        let layout = self.side_layout();
        let row = |top: f32| LogicalRect {
            left: left + INNER_LEFT,
            top,
            right: left + INNER_RIGHT,
            bottom: top + ACTION_HEIGHT,
        };
        let button = |offset: f32| LogicalRect {
            left: left + offset,
            top: layout.foot_top,
            right: left + offset + BUTTON,
            bottom: layout.foot_top + BUTTON,
        };
        Some(match target {
            Target::Account => self.account_head().hit,
            Target::SideItem(index) => row(layout.slots.iter().find(|slot| slot.index == index)?.top),
            Target::SideIcon(index, entry) => {
                let cell = icon_cell(layout.slots.iter().find(|slot| slot.index == index)?.top, entry);
                LogicalRect {
                    left: left + cell.left,
                    right: left + cell.right,
                    ..cell
                }
            }
            Target::SideMore => row(layout.more?.top),
            Target::Gear => button(self.foot_lefts().0 - left),
            Target::Power => button(self.foot_lefts().1 - left),
            Target::SideAdd => LogicalRect {
                right: left + ADD_RIGHT,
                ..button(ADD_LEFT)
            },
            _ => return None,
        })
    }

    /// The arrow toward the grid from the panel.
    fn toward_grid(&self) -> StartKey {
        match self.side {
            PanelSide::Left => StartKey::Right,
            PanelSide::Right => StartKey::Left,
        }
    }

    /// The arrow toward the panel from the grid.
    pub(super) fn toward_side(&self) -> StartKey {
        match self.side {
            PanelSide::Left => StartKey::Left,
            PanelSide::Right => StartKey::Right,
        }
    }

    /// An arrow while the panel has the focus; `None` when it is elsewhere.
    pub(super) fn side_arrow(&mut self, key: StartKey) -> Option<StartOutcome> {
        let focus = self.focus?;
        let stops = self.side_stops();
        let at = stops.iter().position(|stop| match (*stop, focus) {
            (Target::SideIcon(index, _), Target::SideIcon(row, _)) => index == row,
            (stop, focus) => stop == focus,
        })?;
        let toward_grid = key == self.toward_grid();
        let foot_account = self.foot_account();
        Some(match (focus, key) {
            (Target::SideIcon(index, entry), StartKey::Left | StartKey::Right) => {
                let count = match self.runs.commands.side.get(index) {
                    Some(SideSlot::Icons(entries)) => entries.len(),
                    _ => 0,
                };
                let next = if key == StartKey::Left { entry.checked_sub(1) } else { Some(entry + 1) };
                match next.filter(|next| *next < count) {
                    Some(next) => self.focus_stop(Some(Target::SideIcon(index, next))),
                    None if toward_grid => self.cross_to_grid(focus),
                    None => StartOutcome::unchanged(),
                }
            }
            (Target::Account, StartKey::Right) if foot_account => self.focus_stop(Some(Target::Gear)),
            (Target::Gear, StartKey::Left) if foot_account => self.focus_stop(Some(Target::Account)),
            (Target::Account, StartKey::Down) if foot_account => StartOutcome::unchanged(),
            (Target::Gear, StartKey::Right) => self.focus_stop(Some(Target::Power)),
            (Target::Power, StartKey::Left) => self.focus_stop(Some(Target::Gear)),
            (Target::Power, StartKey::Right) if stops.contains(&Target::SideAdd) => {
                self.focus_stop(Some(Target::SideAdd))
            }
            (Target::SideAdd, StartKey::Left) => self.focus_stop(Some(Target::Power)),
            (_, StartKey::Left | StartKey::Right) if toward_grid => self.cross_to_grid(focus),
            (_, StartKey::Up) => {
                // The account (on the foot line), Gear, Power and "+ Add" share
                // one line: Up from any leaves it.
                let foot = matches!(focus, Target::Gear | Target::Power | Target::SideAdd)
                    || (focus == Target::Account && foot_account);
                let first = if foot_account { Target::Account } else { Target::Gear };
                let line = stops.iter().position(|stop| *stop == first).filter(|_| foot).unwrap_or(at);
                match line.checked_sub(1).and_then(|index| stops.get(index)) {
                    Some(up) => self.focus_stop(Some(*up)),
                    None => StartOutcome::unchanged(),
                }
            }
            (Target::Gear | Target::Power | Target::SideAdd, StartKey::Down) => StartOutcome::unchanged(),
            (_, StartKey::Down) => match stops.get(at + 1) {
                Some(down) => self.focus_stop(Some(*down)),
                None => StartOutcome::unchanged(),
            },
            _ => StartOutcome::unchanged(),
        })
    }

    /// Across the seam from the panel: the drawn stop of the page nearest the
    /// line `from` sits on.
    fn cross_to_grid(&mut self, from: Target) -> StartOutcome {
        let Some(place) = self.side_place(from) else {
            return StartOutcome::unchanged();
        };
        let middle = (place.top + place.bottom) / 2.0;
        let toward_left = self.toward_grid() == StartKey::Left;
        let nearest = self
            .page_stops()
            .into_iter()
            .filter(|stop| !stop.is_panel())
            .min_by(|one, other| {
                let score = |rect: LogicalRect| {
                    let edge = if toward_left { -rect.right } else { rect.left };
                    ((rect.top + rect.bottom) / 2.0 - middle).abs() * 4.0 + edge
                };
                score(one.place).total_cmp(&score(other.place))
            });
        match nearest {
            Some(stop) => self.focus_stop(Some(stop.target)),
            None => StartOutcome::unchanged(),
        }
    }

    /// Across the seam from the grid: the panel's stop nearest the line of
    /// `from`, a tile's place.
    pub(super) fn cross_to_side(&mut self, from: LogicalRect) -> StartOutcome {
        let middle = (from.top + from.bottom) / 2.0;
        let nearest = self
            .side_stops()
            .into_iter()
            .filter_map(|stop| Some((stop, self.side_place(stop)?)))
            .min_by(|(_, one), (_, other)| {
                let distance = |rect: &LogicalRect| ((rect.top + rect.bottom) / 2.0 - middle).abs();
                distance(one).total_cmp(&distance(other))
            });
        match nearest {
            Some((stop, _)) => self.focus_stop(Some(stop)),
            None => StartOutcome::unchanged(),
        }
    }

    /// Left and Right on the page bar: the page before or after, the focus
    /// staying on the bar.
    pub(super) fn page_bar_arrow(&mut self, key: StartKey) -> Option<StartOutcome> {
        let Some(Target::PageDot(_)) = self.focus else {
            return None;
        };
        let step = match key {
            StartKey::Left => -1,
            StartKey::Right => 1,
            _ => return Some(StartOutcome::unchanged()),
        };
        let outcome = self.flip_page(step);
        self.focus = Some(Target::PageDot(self.page));
        Some(outcome)
    }
}
