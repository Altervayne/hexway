//! The boxes of a ring in the window's DIPs: each cell and the hub, inside a
//! cell the icon, the name's lines and the reason, and the outlines dashed.

// -- Crate Imports --
use super::{ICON_SIDE, RingFace, RingStage, signposts};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ring::{CELL_RADIUS, Cell, HUB_RADIUS, Point, Rect};
use super::name_fit::{Fitted, fit_name};

/// The pitch of a name's lines, and of the reason's line.
const NAME_PITCH: f32 = 14.0;
/// The size of a comb cell's name, `TextStyle::Caption`'s.
const NAME_SIZE: f32 = 12.0;
pub(super) const WHY_PITCH: f32 = 13.0;
pub(super) const NAME_LINES: usize = 2;

/// The half width of a unit hexagon standing on a point.
const HALF_WIDTH: f32 = 0.866_025_4;
const SQUARE_ROOT_OF_THREE: f32 = 1.732_050_8;

impl RingStage {
    pub(in crate::ui) fn point(&self, at: Point) -> LogicalPoint {
        LogicalPoint {
            x: self.centre.x + at.x as f32 * self.size,
            y: self.centre.y + at.y as f32 * self.size,
        }
    }

    pub(in crate::ui) fn rect(&self, ring: Rect) -> LogicalRect {
        let top_left = self.point(Point::new(ring.left, ring.top));
        let bottom_right = self.point(Point::new(ring.right, ring.bottom));
        LogicalRect { left: top_left.x, top: top_left.y, right: bottom_right.x, bottom: bottom_right.y }
    }
}

fn around(centre: LogicalPoint, width: f32, height: f32) -> LogicalRect {
    LogicalRect {
        left: centre.x - width / 2.0,
        top: centre.y - height / 2.0,
        right: centre.x + width / 2.0,
        bottom: centre.y + height / 2.0,
    }
}

/// The box of a cell's hexagon, which stands on a point, or a signpost's plate.
pub(super) fn cell_bounds(stage: &RingStage, cell: &Cell) -> LogicalRect {
    if cell.spoke.is_some() {
        return stage.rect(cell.content);
    }
    let radius = CELL_RADIUS as f32 * stage.size;
    around(stage.point(cell.centre), 2.0 * radius * HALF_WIDTH, 2.0 * radius)
}

/// The box of the hub's hexagon, which lies on a side.
pub(super) fn hub_bounds(stage: &RingStage) -> LogicalRect {
    let radius = HUB_RADIUS as f32 * stage.size;
    around(stage.centre, 2.0 * radius, 2.0 * radius * HALF_WIDTH)
}

#[derive(Clone, Debug)]
pub(super) struct Content {
    pub(super) icon: LogicalRect,
    pub(super) names: Vec<(String, LogicalRect)>,
    /// The size the name is drawn at, smaller where only that shows it whole.
    pub(super) name_size: f32,
    pub(super) why: Option<(String, LogicalRect)>,
    /// The mark of an item that opens a second ring.
    pub(super) chevron: LogicalRect,
}

/// An item's icon, name and reason, stacked and centred in its cell, or side
/// by side on its signpost. In a cell a reason takes the name's second line.
pub(super) fn content(measure: &dyn Fn(&str) -> f32, face: &RingFace, stage: &RingStage, cell: &Cell) -> Content {
    if cell.spoke.is_some() {
        return signposts::content(measure, face, stage, cell);
    }
    let area = stage.rect(cell.content);
    let centre = stage.point(cell.centre);
    let under = if face.why.is_some() { WHY_PITCH } else { 0.0 };
    let tall = |lines: usize| ICON_SIDE + NAME_PITCH * lines as f32 + under;
    // As wide as the content box, or as the hexagon is at the further edge of
    // a row from its middle, whichever is less.
    let across = |top: f32, height: f32| {
        let furthest = (-top).max(top + height);
        area.width().min(2.0 * (CELL_RADIUS as f32 * stage.size - furthest) * SQUARE_ROOT_OF_THREE)
    };
    let width = |lines: usize, place: usize| across(ICON_SIDE + NAME_PITCH * place as f32 - tall(lines) / 2.0, NAME_PITCH);
    let most = if face.why.is_some() { 1 } else { NAME_LINES };
    let Fitted { lines: names, size: name_size } = fit_name(measure, &face.name, NAME_SIZE, most, &width);
    let lines = names.len();
    let mut top = centre.y - tall(lines) / 2.0;
    let mut row = |width: f32, height: f32| {
        let bounds = LogicalRect { left: centre.x - width / 2.0, top, right: centre.x + width / 2.0, bottom: top + height };
        top += height;
        bounds
    };
    let icon = row(ICON_SIDE, ICON_SIDE);
    let names = names.into_iter().enumerate().map(|(place, line)| (line, row(width(lines, place), NAME_PITCH))).collect();
    let under_names = ICON_SIDE + NAME_PITCH * lines as f32 - tall(lines) / 2.0;
    let why = face.why.clone().map(|why| (why, row(across(under_names, WHY_PITCH), WHY_PITCH)));
    let chevron = LogicalRect { left: area.right - 10.0, top: area.top, right: area.right + 2.0, bottom: area.top + 12.0 };
    Content { icon, names, name_size, why, chevron }
}

/// The corners of a cell, clockwise from the top.
pub(super) fn hexagon_corners(bounds: LogicalRect) -> Vec<LogicalPoint> {
    let (x, width) = ((bounds.left + bounds.right) / 2.0, bounds.width() / 2.0);
    let (top, bottom, quarter) = (bounds.top, bounds.bottom, bounds.height() / 4.0);
    let at = |x: f32, y: f32| LogicalPoint { x, y };
    vec![
        at(x, top),
        at(x + width, top + quarter),
        at(x + width, bottom - quarter),
        at(x, bottom),
        at(x - width, bottom - quarter),
        at(x - width, top + quarter),
    ]
}

/// The corners of a signpost's plate, clockwise from its top left: the top left
/// and the bottom right cut by `cut`.
pub(super) fn plate_corners(bounds: LogicalRect, cut: f32) -> Vec<LogicalPoint> {
    let LogicalRect { left, top, right, bottom } = bounds;
    let at = |x: f32, y: f32| LogicalPoint { x, y };
    if cut <= 0.0 {
        return vec![at(left, top), at(right, top), at(right, bottom), at(left, bottom)];
    }
    vec![at(left + cut, top), at(right, top), at(right, bottom - cut), at(right - cut, bottom), at(left, bottom), at(left, top + cut)]
}

/// The outline through `corners` as points, each corner rounded by `corner`
/// DIPs, for a stroke no shape draws.
pub(super) fn outline_points(corners: &[LogicalPoint], corner: f32) -> Vec<LogicalPoint> {
    let count = corners.len();
    let at = |x: f32, y: f32| LogicalPoint { x, y };
    let mut points = Vec::new();
    for (index, &point) in corners.iter().enumerate() {
        let toward = |other: LogicalPoint| {
            let length = (other.x - point.x).hypot(other.y - point.y);
            let share = corner.min(length / 2.0) / length;
            at(point.x + (other.x - point.x) * share, point.y + (other.y - point.y) * share)
        };
        let start = toward(corners[(index + count - 1) % count]);
        let end = toward(corners[(index + 1) % count]);
        if corner <= 0.0 {
            points.push(point);
            continue;
        }
        for step in 0..=4 {
            let along = step as f32 / 4.0;
            let back = 1.0 - along;
            let blend = |start: f32, point: f32, end: f32| {
                back * back * start + 2.0 * back * along * point + along * along * end
            };
            points.push(at(blend(start.x, point.x, end.x), blend(start.y, point.y, end.y)));
        }
    }
    points
}

/// The closed outline through `points` cut into dashes and gaps of `length`.
pub(in crate::ui) fn dashes(points: &[LogicalPoint], length: f32) -> Vec<(LogicalPoint, LogicalPoint)> {
    let mut drawn = Vec::new();
    // What is left of the dash or the gap under way.
    let (mut left, mut inked) = (length, true);
    for (index, &from) in points.iter().enumerate() {
        let to = points[(index + 1) % points.len()];
        let side = (to.x - from.x).hypot(to.y - from.y);
        let at = |along: f32| LogicalPoint {
            x: from.x + (to.x - from.x) * along / side,
            y: from.y + (to.y - from.y) * along / side,
        };
        let mut done = 0.0;
        while side - done > 0.001 {
            let step = left.min(side - done);
            if inked {
                drawn.push((at(done), at(done + step)));
            }
            done += step;
            left -= step;
            if left <= 0.001 {
                (left, inked) = (length, !inked);
            }
        }
    }
    drawn
}
