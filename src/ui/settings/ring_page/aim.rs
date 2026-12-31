//! What a dragged item is over: a slot, the gap between two, the strip or the
//! way back, read from where the card last drew them.

// -- Crate Imports --
use super::RingPart;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ring::{Cell, HUB_RADIUS, Point};
use crate::ui::RingStage;
use crate::ui::settings::SettingsView;
use crate::ui::settings::target::Target;

/// How near a hexagon's middle counts as on it, and how far outside the
/// outermost cell's middle still aims, in ring units.
const ON_CELL: f64 = 32.0;
const BEYOND: f64 = 34.0;

/// What a dragged item is over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum RingOver {
    #[default]
    Nothing,
    Slot(usize),
    /// Just before this slot.
    Gap(usize),
    /// The strip, which removes.
    Strip,
    /// The way back out of a second ring.
    Back,
}

/// Where the card drew what a drag aims at.
#[derive(Clone, Debug, Default)]
pub(super) struct RingMap {
    pub(super) stage: Option<RingStage>,
    pub(super) cells: Vec<Cell>,
    /// How many cells come before the first slot's.
    pub(super) offset: usize,
    pub(super) lines: Vec<LogicalRect>,
    pub(super) strip: Option<LogicalRect>,
}

impl SettingsView {
    pub(super) fn ring_aim(&self, at: LogicalPoint) -> RingOver {
        let map = &self.ring_input.map;
        if map.strip.is_some_and(|strip| strip.contains(at)) {
            return RingOver::Strip;
        }
        let on = |part| self.hits.iter().any(|(bounds, target)| *target == Target::Ring(part) && bounds.contains(at));
        if on(RingPart::Back) {
            return RingOver::Back;
        }
        if let Some(line) = map.lines.iter().position(|line| line.contains(at)) {
            let bounds = map.lines[line];
            let down = (at.y - bounds.top) / bounds.height();
            return match () {
                () if self.model.ring.line(line).is_none() => RingOver::Slot(line),
                () if down < 0.25 => RingOver::Gap(line),
                () if down > 0.75 => RingOver::Gap(line + 1),
                () => RingOver::Slot(line),
            };
        }
        match map.stage {
            Some(stage) if map.lines.is_empty() => self.ring_aim_cells(stage, at),
            _ => RingOver::Nothing,
        }
    }

    fn ring_aim_cells(&self, stage: RingStage, at: LogicalPoint) -> RingOver {
        let (cells, offset) = (&self.ring_input.map.cells, self.ring_input.map.offset);
        let unit = |along: f32| f64::from(along / stage.size);
        let point = Point::new(unit(at.x - stage.centre.x), unit(at.y - stage.centre.y));
        let from_centre = point.distance_to(Point::default());
        let reach = cells.iter().map(|cell| cell.centre.distance_to(Point::default())).fold(0.0, f64::max);
        if from_centre < HUB_RADIUS || from_centre > reach + BEYOND {
            return RingOver::Nothing;
        }
        let far = |index: usize| cells[index].centre.distance_to(point);
        let Some(nearest) = (0..cells.len()).min_by(|one, other| far(*one).total_cmp(&far(*other))) else {
            return RingOver::Nothing;
        };
        let cell = &cells[nearest];
        let inside = match cell.spoke {
            None => far(nearest) <= ON_CELL,
            Some(_) => {
                let height = cell.content.bottom - cell.content.top;
                (cell.content.left..cell.content.right).contains(&point.x) && (point.y - cell.centre.y).abs() < height * 0.34
            }
        };
        let slot = nearest.checked_sub(offset);
        match slot {
            None if inside => return RingOver::Back,
            // A second ring with nothing in it has no gap to take a drop.
            _ if self.model.ring.shown().is_empty() => return RingOver::Slot(0),
            Some(slot) if inside || self.model.ring.line(slot).is_none() => return RingOver::Slot(slot),
            _ => {}
        }
        let count = cells.len() - offset;
        let after = far((nearest + 1) % cells.len()) < far((nearest + cells.len() - 1) % cells.len());
        RingOver::Gap(match (slot, after) {
            (None, true) => 0,
            (None, false) => count,
            (Some(slot), true) => slot + 1,
            (Some(0), false) if offset == 0 => count,
            (Some(slot), false) => slot,
        })
    }
}
