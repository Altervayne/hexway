//! Dragging in the side panel, in edit mode. An item or an icon pressed and
//! moved 8 DIP lifts; it stays outlined in its place while an insertion line
//! shows where it lands: between two items, or between two icons of a row an
//! action or an icon moves into. A row that is full refuses, its outline in
//! the critical colour and the cue naming the item with "This row is full";
//! an icon row and a divider never go into a row. Over the grid an action or
//! an icon shows the medium tile it would pin there and "Pin to Start"; its
//! release pins it, the panel keeping the item, or says the page has no room
//! there. The release makes the move; Esc, a lost capture or a release
//! anywhere that lands nothing leaves the panel as it was. Where a drop lands
//! is aimed from the panel and the page as they are drawn at each move.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::config::{Anchor, GRID_COLUMNS, ICON_ROW_CAP, SideEdit, cell_at};
use crate::render::LogicalPoint;
use crate::ui::start::commands::SideSlot;
use crate::ui::start::flow::PITCH;
use crate::ui::start::side_panel::{CELLS_ACROSS, CELL_PITCH, INNER_LEFT, SideLayout, icon_cell};
use crate::ui::start::start_copy::NO_ROOM;
use crate::ui::start::{SideAction, Start, StartAction, StartOutcome};

/// Where a drop over the side panel, or from it over the grid, lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::start) enum SideDrop {
    /// Before the shown item `index` (at the end past them), the line at `y`.
    Between { index: usize, y: f32 },
    /// Into the icon row `row`, before its icon `position`.
    InRow { row: usize, position: usize },
    /// Over the icon row `row`, which is full.
    Full(usize),
    /// Over the grid: a medium tile pinned with its top-left at `cell`.
    Grid { cell: Anchor },
}

/// The footprint a panel item pinned to the grid takes: a medium tile.
pub(in crate::ui::start) const PINNED: (u32, u32) = (2, 2);

/// What a drag in the panel holds: an item by its place, or an icon of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start) struct SideHold {
    pub(in crate::ui::start) index: usize,
    pub(in crate::ui::start) entry: Option<usize>,
}

/// A drag under way in the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::start) struct SideDrag {
    pub(in crate::ui::start) held: SideHold,
    pub(in crate::ui::start) pointer: LogicalPoint,
    pub(in crate::ui::start) drop: Option<SideDrop>,
}

/// Where a drop at `point` lands, the panel's `left` edge at `left`, for an
/// item that goes into a row (`into_rows`) or not: inside a row the pointer
/// is over, else between the items around it; `None` off the panel's items.
pub(in crate::ui::start) fn side_drop_at(
    items: &[SideSlot],
    layout: &SideLayout,
    (point, left): (LogicalPoint, f32),
    (into_rows, own_row): (bool, Option<usize>),
) -> Option<SideDrop> {
    let x = point.x - left;
    if !(0.0..=256.0).contains(&x) || point.y < layout.top - 8.0 || point.y > layout.bottom {
        return None;
    }
    for place in &layout.slots {
        let over = point.y >= place.top && point.y < place.top + place.height;
        let Some(SideSlot::Icons(entries)) = items.get(place.index).filter(|_| over && into_rows) else {
            continue;
        };
        if entries.len() >= ICON_ROW_CAP && own_row != Some(place.index) {
            return Some(SideDrop::Full(place.index));
        }
        let line = ((point.y - place.top) / 48.0).floor().max(0.0) as usize;
        let column = ((x - INNER_LEFT) / CELL_PITCH).round().clamp(0.0, CELLS_ACROSS as f32) as usize;
        let position = (line * CELLS_ACROSS + column).min(entries.len());
        return Some(SideDrop::InRow { row: place.index, position });
    }
    let before = layout
        .slots
        .iter()
        .find(|place| point.y < place.top + place.height / 2.0)
        .map_or(layout.slots.len(), |place| place.index);
    let y = layout
        .slots
        .iter()
        .find(|place| place.index == before)
        .map_or_else(|| layout.slots.last().map_or(layout.top, |last| last.top + last.height), |place| place.top);
    Some(SideDrop::Between { index: before, y })
}

/// The edit a drop of `held` at `drop` makes; `None` for one that changes
/// nothing.
pub(in crate::ui::start) fn side_drop_edit(held: SideHold, drop: SideDrop) -> Option<SideEdit> {
    let SideHold { index, entry } = held;
    match (entry, drop) {
        (_, SideDrop::Full(_) | SideDrop::Grid { .. }) => None,
        (None, SideDrop::Between { index: before, .. }) => {
            let to = if before > index { before - 1 } else { before };
            (to != index).then_some(SideEdit::Move { from: index, to })
        }
        (None, SideDrop::InRow { row, position }) => (row != index).then_some(SideEdit::IntoRow { from: index, row, position }),
        (Some(entry), SideDrop::InRow { row, position }) => Some(SideEdit::IconAcross { index, entry, row, position }),
        (Some(entry), SideDrop::Between { index: at, .. }) => Some(SideEdit::IconOut { index, entry, at }),
    }
}

impl Start {
    /// Lift the item or icon `held` in the panel at `position`.
    pub(in crate::ui::start) fn begin_side_drag(&mut self, held: SideHold, position: LogicalPoint) {
        self.arrange.side_drag = Some(SideDrag {
            held,
            pointer: position,
            drop: None,
        });
        self.arrange.menu = None;
        self.pressed = None;
        self.hover = None;
        self.account.tip = None;
        self.side_drag_moved(position);
    }

    /// The pointer moved with an item or an icon held: aim again.
    pub(in crate::ui::start) fn side_drag_moved(&mut self, position: LogicalPoint) -> StartOutcome {
        let Some(drag) = self.arrange.side_drag else {
            return StartOutcome::unchanged();
        };
        // An action or an icon goes into a row, and pins to the grid.
        let runs = drag.held.entry.is_some()
            || matches!(self.runs.commands.side.get(drag.held.index), Some(SideSlot::Action(_)));
        let own_row = drag.held.entry.map(|_| drag.held.index);
        let left = self.geometry().side.left;
        let drop = side_drop_at(&self.runs.commands.side, &self.side_layout(), (position, left), (runs, own_row))
            .or_else(|| self.grid_cell_at(position).filter(|_| runs).map(|cell| SideDrop::Grid { cell }));
        self.arrange.side_drag = Some(SideDrag { pointer: position, drop, ..drag });
        self.motion.page_changed_in_place();
        StartOutcome::redraw(true)
    }

    /// The cell a medium tile pinned at `position` over the grid takes, kept
    /// on the rows shown; `None` off the grid or away from Home's pages.
    fn grid_cell_at(&self, position: LogicalPoint) -> Option<Anchor> {
        if self.in_results() || self.arrange.all_apps.is_some() || self.arrange.folder.is_some() {
            return None;
        }
        let body = self.geometry().body;
        let rows = self.shown_rows();
        let (x, y) = (position.x - body.left, position.y - body.top);
        if x < 0.0 || x >= body.width() || y < 0.0 || y >= rows as f32 * PITCH {
            return None;
        }
        let column = ((x / PITCH).floor() as u32).min(GRID_COLUMNS - PINNED.0);
        let row = ((y / PITCH).floor() as u32).min(rows.saturating_sub(PINNED.1));
        Some((column, row))
    }

    /// Whether a medium tile pinned at `cell` on the page shown has room
    /// there: no item, and no cell kept for an item shown away from it.
    pub(in crate::ui::start) fn pin_fits(&self, cell: Anchor) -> bool {
        let pinned = cell_at(cell, PINNED);
        let reserved = self.reserved_homes(self.shown_rows());
        let mut taken = self.current_cells().iter().chain(reserved.iter().map(|(_, cell)| cell));
        !taken.any(|other| {
            pinned.column < other.column + other.columns
                && other.column < pinned.column + pinned.columns
                && pinned.row < other.row + other.rows
                && other.row < pinned.row + pinned.rows
        })
    }

    /// The release: the move it makes, the pin, or the page's refusal.
    pub(in crate::ui::start) fn side_drag_released(&mut self, position: LogicalPoint) -> StartOutcome {
        self.side_drag_moved(position);
        let Some(drag) = self.arrange.side_drag.take() else {
            return StartOutcome::unchanged();
        };
        self.arrange.press = None;
        self.motion.page_changed_in_place();
        if let Some(SideDrop::Grid { cell }) = drag.drop {
            if !self.pin_fits(cell) {
                self.say(self.text(NO_ROOM).to_owned(), Instant::now());
                return StartOutcome::redraw(true);
            }
            let (index, entry) = (drag.held.index, drag.held.entry);
            let pin = SideAction::Pin { index, entry, page: self.page, cell: Some(cell) };
            return StartOutcome::action(StartAction::SidePanel(pin));
        }
        match drag.drop.and_then(|drop| side_drop_edit(drag.held, drop)) {
            Some(edit) => StartOutcome {
                redraw: true,
                ..self.send_side_edit(edit, None)
            },
            None => StartOutcome::redraw(true),
        }
    }

    /// End a drag in the panel where it is: nothing moves.
    pub(in crate::ui::start) fn cancel_side_drag(&mut self) -> bool {
        let cancelled = self.arrange.side_drag.take().is_some();
        if cancelled {
            self.arrange.press = None;
            self.motion.page_changed_in_place();
        }
        cancelled
    }

    /// Where an icon at `entry` of the row whose slot starts at `top` sits,
    /// for the insertion line before it.
    pub(in crate::ui::start) fn side_row_line(&self, top: f32, position: usize) -> (f32, f32) {
        let cell = icon_cell(top, position);
        (self.geometry().side.left + cell.left - 4.0, cell.top + 2.0)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SideDrop, SideHold, side_drop_at, side_drop_edit};
    use crate::config::SideEdit;
    use crate::render::LogicalPoint;
    use crate::ui::QuickAction;
    use crate::ui::start::commands::{SideSlot, SideTarget};
    use crate::ui::start::geometry::start_size;
    use crate::config::{AccountLayout, NotchSize};
    use crate::ui::start::account_head::HeadGeometry;
    use crate::ui::start::side_panel::side_layout;

    fn action(label: &str) -> SideTarget {
        SideTarget::Action { label: label.to_owned(), action: QuickAction::Lock }
    }

    fn icons(count: usize) -> SideSlot {
        SideSlot::Icons((0..count).map(|index| action(&format!("i{index}"))).collect())
    }

    /// A full row, a divider, then four actions.
    fn panel() -> Vec<SideSlot> {
        let mut items = vec![icons(5), SideSlot::Divider];
        items.extend(["a", "b", "c", "d"].map(|label| SideSlot::Action(action(label))));
        items
    }

    fn at(x: f32, y: f32) -> (LogicalPoint, f32) {
        (LogicalPoint { x, y }, 600.0)
    }

    #[test]
    fn an_action_over_a_full_row_is_refused_and_between_items_lands_at_the_line() {
        let items = panel();
        let height = start_size(12).height;
        let top = HeadGeometry::of(AccountLayout::Compact, NotchSize::Medium, 0.0, height).items_top;
        let layout = side_layout(&items, height, top);
        // The row is 64..112, the divider 112..136, "a" 136..176.
        assert_eq!(side_drop_at(&items, &layout, at(700.0, 80.0), (true, None)), Some(SideDrop::Full(0)));
        assert_eq!(
            side_drop_at(&items, &layout, at(700.0, 150.0), (true, None)),
            Some(SideDrop::Between { index: 2, y: 136.0 })
        );
        assert_eq!(side_drop_at(&items, &layout, at(500.0, 150.0), (true, None)), None, "off the panel");
        let row = side_drop_at(&items, &layout, at(700.0, 80.0), (true, Some(0)));
        assert_eq!(row, Some(SideDrop::InRow { row: 0, position: 2 }), "its own row takes it back");
        let divider = side_drop_at(&items, &layout, at(700.0, 80.0), (false, None));
        assert_eq!(divider, Some(SideDrop::Between { index: 0, y: 64.0 }), "a divider never goes into a row");
    }

    #[test]
    fn a_drop_makes_the_move_it_shows_and_one_in_its_own_place_makes_none() {
        let item = |index| SideHold { index, entry: None };
        let between = |index| SideDrop::Between { index, y: 0.0 };
        assert_eq!(side_drop_edit(item(5), between(3)), Some(SideEdit::Move { from: 5, to: 3 }));
        assert_eq!(side_drop_edit(item(2), between(5)), Some(SideEdit::Move { from: 2, to: 4 }));
        assert_eq!(side_drop_edit(item(2), between(3)), None, "just under itself");
        assert_eq!(side_drop_edit(item(2), between(2)), None, "just over itself");
        let into = SideDrop::InRow { row: 0, position: 1 };
        assert_eq!(side_drop_edit(item(3), into), Some(SideEdit::IntoRow { from: 3, row: 0, position: 1 }));
        let icon = SideHold { index: 0, entry: Some(1) };
        assert_eq!(side_drop_edit(icon, between(3)), Some(SideEdit::IconOut { index: 0, entry: 1, at: 3 }));
        assert_eq!(side_drop_edit(icon, SideDrop::Full(4)), None);
    }
}
