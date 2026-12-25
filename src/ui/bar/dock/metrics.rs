//! The dock's measures, in DIPs. The icon steps down when the row runs out of
//! room, and the plate, its cells and its corners follow the icon; the band
//! keeps one size at every step, and the window one height whatever the band.
//! Each button's element is its whole column of the plate, and what it draws
//! sits at fixed distances from the column's bottom.

// -- Crate Imports --
use crate::render::{LogicalRect, Shape};

/// How far the plate stands off the screen's edge.
pub(super) const EDGE_GAP: f32 = 8.0;
/// The height of the dock's window, whatever part of it is its band.
pub(in crate::ui::bar) const DOCK_WINDOW: f32 = 128.0;
/// The room at the head of that window icons grow into; nothing of a dock at
/// rest is drawn there.
pub(in crate::ui::bar) const DOCK_HEADROOM: f32 = 40.0;
/// The least room between the plate and each side of the screen.
pub(super) const SIDE_ROOM: f32 = 16.0;
/// The plate's padding before the first cell and after the last.
pub(super) const PADDING: f32 = 5.0;
/// The room a separator takes along the row.
pub(super) const SEPARATOR_ROOM: f32 = 17.0;
/// The plate above the icons, and below them, where the marks sit.
const HEAD: f32 = 9.0;
pub(super) const FOOT: f32 = 14.0;
/// How far the plate behind a hovered or open icon reaches past the icon,
/// which is also the icon's margin in its cell.
pub(super) const BACK_REACH: f32 = 4.0;
const BACK_RADIUS: f32 = 14.0;
/// The radius of a tile's corners, of its side.
const TILE_ROUNDING: f32 = 0.25;
/// What an icon standing on the neutral plate leaves of it all round.
const STAND_INSET: f32 = 6.0;
/// How deep the console's corner cuts are, of the shape's height: one ratio from
/// the plate down to the tiles.
const CONSOLE_CUT: f32 = 1.0 / 6.0;
/// How far off its cell's length a column still holds its icon at rest size:
/// what a ridden button's place loses in arithmetic.
const AT_REST: f32 = 1e-3;

/// The icon's size, from the largest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui::bar) enum IconStep {
    #[default]
    Large,
    Medium,
    Small,
}

impl IconStep {
    pub(in crate::ui::bar) const ALL: [IconStep; 3] = [IconStep::Large, IconStep::Medium, IconStep::Small];

    /// The icon's side.
    pub(in crate::ui::bar) fn icon(self) -> f32 {
        match self {
            IconStep::Large => 48.0,
            IconStep::Medium => 44.0,
            IconStep::Small => 40.0,
        }
    }

    /// The side of an icon standing on the neutral plate.
    pub(in crate::ui::bar) fn standing_icon(self) -> f32 {
        self.icon() - STAND_INSET * 2.0
    }

    /// One button's length along the row.
    pub(super) fn cell(self) -> f32 {
        self.icon() + BACK_REACH * 2.0
    }

    /// The plate's height and its corners' radius.
    pub(super) fn plate_height(self) -> f32 {
        HEAD + self.icon() + FOOT
    }

    pub(in crate::ui::bar) fn plate_radius(self) -> f32 {
        self.icon() * TILE_ROUNDING + HEAD
    }
}

/// The dock's plate: the step of its icons, and how far it has gone from
/// floating under its row, at 0, to a bar from side to side of the screen, at 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::bar) struct DockPlate {
    pub(in crate::ui::bar) step: IconStep,
    pub(in crate::ui::bar) wide: f32,
}

impl DockPlate {
    /// The floating plate of `step`.
    pub(in crate::ui::bar) fn floating(step: IconStep) -> DockPlate {
        DockPlate { step, wide: 0.0 }
    }

    /// How much it still floats: the share of its shadow and of its corners.
    pub(in crate::ui::bar) fn floats(self) -> f32 {
        1.0 - self.wide
    }

    pub(in crate::ui::bar) fn radius(self) -> f32 {
        self.step.plate_radius() * self.floats()
    }

    /// Its outline over `bounds`, as `dock_shape` gives a floating one's.
    pub(in crate::ui::bar) fn shape(self, bounds: LogicalRect, console: bool) -> Shape {
        match console {
            true => Shape::Chamfer { bounds, cut: bounds.height() * CONSOLE_CUT * self.floats() },
            false => Shape::RoundedRect { bounds, radius: self.radius() },
        }
    }
}

/// The growth `ratio`, a length over what it is at rest, stands for: exactly 1 at rest.
pub(super) fn grown_by(ratio: f32) -> f32 {
    if (ratio - 1.0).abs() > AT_REST { ratio } else { 1.0 }
}

/// How much larger than at rest the icon in `tile` of a plate of `step` stands.
pub(super) fn tile_growth(tile: LogicalRect, step: IconStep) -> f32 {
    grown_by(tile.width() / step.icon())
}

/// The icon's box in its `column` of the plate: as much larger than the step's
/// as the column is longer than its cell, standing on the same foot.
pub(in crate::ui::bar) fn tile_rect(column: LogicalRect, step: IconStep) -> LogicalRect {
    let side = step.icon() * grown_by(column.width() / step.cell());
    let left = (column.left + column.right - side) / 2.0;
    let bottom = column.bottom - FOOT;
    LogicalRect { left, top: bottom - side, right: left + side, bottom }
}

/// The plate behind a hovered or open icon, in the icon's `column`.
pub(in crate::ui::bar) fn back_plate_rect(column: LogicalRect, step: IconStep) -> LogicalRect {
    let tile = tile_rect(column, step);
    LogicalRect { top: tile.top - BACK_REACH, bottom: tile.bottom + BACK_REACH, ..column }
}

/// Its shape, which a call's breath takes too.
pub(in crate::ui::bar) fn back_plate(column: LogicalRect, step: IconStep, console: bool) -> Shape {
    dock_shape(back_plate_rect(column, step), BACK_RADIUS, console)
}

/// The outline of anything standing on or behind the dock's row: rounded by
/// `radius`, or on console cut at two corners in proportion to its height.
pub(in crate::ui::bar) fn dock_shape(bounds: LogicalRect, radius: f32, console: bool) -> Shape {
    match console {
        true => Shape::Chamfer { bounds, cut: bounds.height() * CONSOLE_CUT },
        false => Shape::RoundedRect { bounds, radius },
    }
}

/// The outline of a tile of the row in `bounds`, as `dock_shape` gives it.
pub(in crate::ui) fn dock_tile_shape(bounds: LogicalRect, console: bool) -> Shape {
    dock_shape(bounds, bounds.width() * TILE_ROUNDING, console)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EDGE_GAP, IconStep, back_plate, dock_shape, dock_tile_shape, tile_rect};
    use crate::render::{LogicalRect, Shape};

    #[test]
    fn console_cuts_every_plate_by_one_ratio_and_premium_rounds_them() {
        for step in IconStep::ALL {
            let bottom = 88.0 - EDGE_GAP;
            let column = LogicalRect { left: 0.0, top: bottom - step.plate_height(), right: step.cell(), bottom };
            let shapes = |console: bool| {
                [
                    dock_shape(LogicalRect { right: 600.0, ..column }, step.plate_radius(), console),
                    back_plate(column, step, console),
                    dock_tile_shape(tile_rect(column, step), console),
                ]
            };
            for shape in shapes(true) {
                let Shape::Chamfer { bounds, cut } = shape else {
                    panic!("{step:?}: {shape:?}");
                };
                assert!((cut / bounds.height() - 1.0 / 6.0).abs() < 1e-4, "{step:?}: {shape:?}");
            }
            assert!(shapes(false).iter().all(|shape| matches!(shape, Shape::RoundedRect { .. })), "{step:?}");
        }
    }
}
