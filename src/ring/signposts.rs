//! The ring as signposts: a name plate per slot round the hub, each with a
//! spoke from it. A plate near straight up or down is centred over the hub;
//! the others make a column on either side. A ring may start at any angle, so
//! plates that would touch stand further out.

// -- Crate Imports --
use super::geometry::{Cell, HUB_RADIUS, Layout, PUSH_DISTANCE, Point, Rect, clear_distance, slot_angle};

/// The least space kept between two plates.
const PLATE_GAP: f64 = 6.0;
/// How far from the ring's centre a spoke starts.
pub(crate) const SPOKE_START: f64 = 36.0;

const WIDTH: f64 = 160.0;
/// A name longer than this, in characters, has a wider plate and two lines.
const LONG_NAME: usize = 15;
const LONG_WIDTH: f64 = 184.0;
/// The height of a plate holding one, two and three lines.
const HEIGHTS: [f64; 3] = [38.0, 46.0, 56.0];

/// A direction with a smaller sine than this, either way, is near straight up
/// or down.
const UPRIGHT: f64 = 0.2;
/// How far the plates centred over the hub stand from it, and with more than
/// `ROOMY` slots.
const RISE: f64 = 114.0;
const HIGH_RISE: f64 = 134.0;
const ROOMY: usize = 6;
/// How far up and down the columns reach.
const COLUMN_RISE: f64 = 106.0;
/// How far a column's plates start from the middle: at the least, and how much
/// more straight to the side.
const INNER: f64 = 42.0;
const BULGE: f64 = 54.0;
/// A plate's width and bulge where a narrow box shows the whole ring.
const NARROW_WIDTH: f64 = 132.0;
const NARROW_BULGE: f64 = 20.0;

/// The size of a slot's plate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plate {
    pub(crate) width: f64,
    pub(crate) height: f64,
    /// How much further from the middle a column's plate stands when its slot
    /// is straight to the side.
    bulge: f64,
}

impl Plate {
    /// The plate of `name`, with a line of its own for a reason under it.
    pub(crate) fn of(name: &str, reason: bool) -> Plate {
        let long = name.chars().count() > LONG_NAME;
        let width = if long { LONG_WIDTH } else { WIDTH };
        Plate { width, height: HEIGHTS[usize::from(long) + usize::from(reason)], bulge: BULGE }
    }
}

/// What the ring is made of, as it opened. The plates keep their sizes when
/// what they show changes, so none moves under a pointer aiming.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Form {
    Comb,
    /// The first ring's plates, and those of the second ring each slot opens,
    /// the way back first.
    Signposts { first: Vec<Plate>, second: Vec<Vec<Plate>> },
}

impl Form {
    /// The same ring with its plates narrower and nearer the middle, to be
    /// shown whole in a narrow box.
    pub(crate) fn narrowed(mut self) -> Form {
        if let Form::Signposts { first, second } = &mut self {
            for plate in first.iter_mut().chain(second.iter_mut().flatten()) {
                (plate.width, plate.bulge) = (NARROW_WIDTH, NARROW_BULGE);
            }
        }
        self
    }

    /// The `count` cells of the first ring, or of the second ring `parent`
    /// opens, the first cell at `from`.
    pub(crate) fn layout(&self, parent: Option<usize>, count: usize, from: f64) -> Layout {
        match self {
            Form::Comb => Layout::comb(count, from),
            Form::Signposts { first, second } => {
                let plates = parent.map_or(Some(first), |parent| second.get(parent));
                Layout { cells: signposts(plates.map_or(&[], Vec::as_slice), from) }
            }
        }
    }

    /// How far from the first ring's centre the second ring of `parent`, of
    /// `count` cells, stands towards `side` when no pointer says where: where
    /// pushing would open it, or further when it would cover the first hub.
    /// `side` is straight up, down, left or right.
    pub(super) fn clear_distance(&self, parent: usize, count: usize, side: f64) -> f64 {
        if *self == Form::Comb {
            return clear_distance(count);
        }
        let back = side + 180.0;
        let reach = self.layout(Some(parent), count, back).extent();
        let towards = Point::polar(back, 1.0);
        let reach = if towards.x.abs() > towards.y.abs() {
            if towards.x > 0.0 { reach.right } else { -reach.left }
        } else if towards.y > 0.0 {
            reach.bottom
        } else {
            -reach.top
        };
        PUSH_DISTANCE.max(reach + PLATE_GAP + HUB_RADIUS)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    /// Centred over the hub, or under it.
    Middle,
    Left,
    Right,
}

/// A plate being placed: its middle's height is settled before its sides are.
struct Stand {
    plate: Plate,
    angle: f64,
    side: Side,
    middle: f64,
}

impl Stand {
    /// The least distance between this plate's middle and `other`'s above or
    /// below it.
    fn pitch(&self, other: &Stand) -> f64 {
        (self.plate.height + other.plate.height) / 2.0 + PLATE_GAP
    }

    /// Where the slot's direction crosses the height `at`, none where it
    /// never does.
    fn crossing(&self, at: f64) -> Option<f64> {
        let towards = Point::polar(self.angle, 1.0);
        (towards.y * at > 0.0).then(|| towards.x / towards.y * at)
    }

    fn cell(&self) -> Cell {
        let Plate { width, height, bulge } = self.plate;
        let (top, bottom) = (self.middle - height / 2.0, self.middle + height / 2.0);
        let sine = self.angle.to_radians().sin().abs();
        // No further out than the slot's own direction, so that one meets the
        // plate.
        let bulge = INNER + bulge * sine.powi(4);
        let inner = self.crossing(self.middle).map_or(bulge, |crossing| bulge.min(crossing.abs()));
        let (left, spoke) = match self.side {
            Side::Middle => {
                let near = if self.middle < 0.0 { bottom } else { top };
                (-width / 2.0, Point::new(self.crossing(near).unwrap_or_default(), near))
            }
            Side::Left => (-inner - width, Point::new(-inner, self.middle)),
            Side::Right => (inner, Point::new(inner, self.middle)),
        };
        let content = Rect { left, top, right: left + width, bottom };
        Cell { angle: self.angle, centre: Point::new(left + width / 2.0, self.middle), content, spoke: Some(spoke) }
    }
}

/// The cells of `plates`, the first one at `from`.
fn signposts(plates: &[Plate], from: f64) -> Vec<Cell> {
    let rise = if plates.len() > ROOMY { HIGH_RISE } else { RISE };
    let mut stands: Vec<Stand> = plates
        .iter()
        .enumerate()
        .map(|(index, &plate)| {
            let angle = slot_angle(index, plates.len(), from);
            let towards = Point::polar(angle, 1.0);
            let (side, reach) = match towards.x {
                x if x.abs() < UPRIGHT => (Side::Middle, rise),
                x if x < 0.0 => (Side::Left, COLUMN_RISE),
                _ => (Side::Right, COLUMN_RISE),
            };
            Stand { plate, angle, side, middle: towards.y * reach }
        })
        .collect();
    spread(&mut stands, Side::Left);
    spread(&mut stands, Side::Right);
    clear_columns(&mut stands);
    stands.iter().map(Stand::cell).collect()
}

/// Move the plates of a column apart, up and down from the one nearest the
/// hub's height, which stays.
fn spread(stands: &mut [Stand], side: Side) {
    let mut column: Vec<&mut Stand> = stands.iter_mut().filter(|stand| stand.side == side).collect();
    column.sort_by(|a, b| a.middle.total_cmp(&b.middle));
    let nearest = (0..column.len()).min_by(|&a, &b| column[a].middle.abs().total_cmp(&column[b].middle.abs()));
    let nearest = nearest.unwrap_or_default();
    for at in nearest + 1..column.len() {
        let least = column[at - 1].middle + column[at].pitch(column[at - 1]);
        column[at].middle = column[at].middle.max(least);
    }
    for at in (0..nearest).rev() {
        let most = column[at + 1].middle - column[at].pitch(column[at + 1]);
        column[at].middle = column[at].middle.min(most);
    }
}

/// Move the plates over and under the hub clear of the columns' ends.
fn clear_columns(stands: &mut [Stand]) {
    for at in 0..stands.len() {
        if stands[at].side != Side::Middle {
            continue;
        }
        let (moved, up) = (&stands[at], stands[at].middle < 0.0);
        let columns = stands.iter().filter(|stand| stand.side != Side::Middle);
        let middle = columns.fold(moved.middle, |middle, stand| match up {
            true => middle.min(stand.middle - moved.pitch(stand)),
            false => middle.max(stand.middle + moved.pitch(stand)),
        });
        stands[at].middle = middle;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::aim::{Aim, aim};
    use super::super::geometry::Rect;
    use super::super::place::{Screen, place};
    use super::*;

    /// Every size a plate has.
    fn sizes() -> [Plate; 4] {
        [("Lock", false), ("Lock", true), ("A name of two lines", false), ("A name of two lines", true)].map(|(name, why)| Plate::of(name, why))
    }

    /// Rings of `count` plates: all alike, and each size among the others.
    fn rings(count: usize) -> Vec<Vec<Plate>> {
        let sizes = sizes();
        let alike = sizes.iter().map(|&size| vec![size; count]);
        let mixed = (0..4).map(|start| (0..count).map(|index| sizes[(start + index * 3) % 4]).collect());
        alike.chain(mixed).collect()
    }

    fn space(a: &Rect, b: &Rect) -> f64 {
        (b.left - a.right).max(a.left - b.right).max(b.top - a.bottom).max(a.top - b.bottom)
    }

    #[test]
    fn a_ring_from_the_top_stands_as_drawn() {
        let short = Plate { width: 160.0, height: 38.0, bulge: BULGE };
        let long = Plate { width: 184.0, height: 46.0, bulge: BULGE };
        assert_eq!((Plate::of("Fifteen letters", false), Plate::of("Sixteen letters!", false)), (short, long));
        assert_eq!((Plate::of("Lock", true).height, Plate::of("Sixteen letters!", true).height), (46.0, 56.0));
        // Each plate's left edge and its middle's height, clockwise.
        let stands = |plates: &[Plate]| -> Vec<(i32, i32)> {
            signposts(plates, 0.0).iter().map(|cell| (cell.content.left.round() as i32, cell.centre.y.round() as i32)).collect()
        };
        let eight = [(-80, -134), (56, -75), (96, 0), (56, 75), (-80, 134), (-216, 75), (-256, 0), (-216, -75)];
        assert_eq!(stands(&[short; 8]), eight);
        assert_eq!(stands(&[short; 6]), [(-80, -114), (72, -53), (72, 53), (-80, 114), (-232, 53), (-232, -53)]);
        assert_eq!(stands(&[short; 3]), [(-80, -114), (72, 53), (-232, 53)]);
        assert_eq!(stands(&[long; 8])[..3], [(-92, -134), (56, -75), (96, 0)]);
    }

    #[test]
    fn no_two_plates_come_near_at_any_start_and_none_reaches_the_hub() {
        for count in 1..=8 {
            for plates in rings(count) {
                for step in 0..720 {
                    let from = f64::from(step) / 2.0;
                    let cells = signposts(&plates, from);
                    let hub = Rect { left: -HUB_RADIUS, top: -HUB_RADIUS, right: HUB_RADIUS, bottom: HUB_RADIUS };
                    for (index, cell) in cells.iter().enumerate() {
                        assert!(space(&cell.content, &hub) >= PLATE_GAP, "{count} from {from}: {cell:?}");
                        for other in &cells[index + 1..] {
                            let between = space(&cell.content, &other.content);
                            assert!(between >= PLATE_GAP - 1e-6, "{count} from {from}: {between}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_slot_s_direction_meets_its_own_plate_first_and_its_spoke_ends_on_it() {
        for count in 1..=8 {
            for plates in rings(count) {
                for step in 0..720 {
                    let from = f64::from(step) / 2.0;
                    let cells = signposts(&plates, from);
                    let at = |point: Point| cells.iter().position(|cell| {
                        let bounds = cell.content;
                        (bounds.left..=bounds.right).contains(&point.x) && (bounds.top..=bounds.bottom).contains(&point.y)
                    });
                    for (index, cell) in cells.iter().enumerate() {
                        let met = (68..700).find_map(|half| at(Point::polar(cell.angle, f64::from(half) / 2.0)));
                        assert_eq!(met, Some(index), "{count} from {from}");
                        let end = cell.spoke.expect("a spoke");
                        assert_eq!(aim(Point::default(), end, count, from, HUB_RADIUS), Aim::Slot(index), "{count} from {from}: {end:?}");
                        let start = Point::polar(cell.angle, SPOKE_START);
                        for share in (0..10).map(|tenth| f64::from(tenth) / 10.0) {
                            let along = Point::new(start.x + (end.x - start.x) * share, start.y + (end.y - start.y) * share);
                            assert!(at(along).is_none_or(|met| met == index), "{count} from {from}: a spoke crosses another plate");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_ring_stays_whole_on_its_screen_at_every_edge_corner_and_scale() {
        for (count, scale, size) in (1..=8).flat_map(|count| [1.0, 1.25, 1.5, 1.75, 2.0].map(|scale| (count, scale, if count % 2 == 0 { 1.2 } else { 0.85 }))) {
            let units = scale * size;
            let bounds = Rect { left: -1920.0, top: 200.0, right: 0.0, bottom: 1280.0 };
            for from in [0.0, 90.0, 180.0, 203.0] {
                let layout = Layout { cells: signposts(&vec![Plate::of("A name of two lines", true); count], from) };
                for x in [bounds.left, -960.0, bounds.right - 1.0] {
                    for y in [bounds.top, 740.0, bounds.bottom - 1.0] {
                        let centre = place(layout.extent(), Point::new(x, y), Screen { bounds, scale }, size);
                        for cell in &layout.cells {
                            let plate = cell.content;
                            assert!(centre.x + plate.left * units >= bounds.left + 7.0 * scale, "{count} at {scale}");
                            assert!(centre.x + plate.right * units <= bounds.right - 7.0 * scale, "{count} at {scale}");
                            assert!(centre.y + plate.top * units >= bounds.top + 7.0 * scale, "{count} at {scale}");
                            assert!(centre.y + plate.bottom * units <= bounds.bottom - 7.0 * scale, "{count} at {scale}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_second_ring_at_its_clear_distance_leaves_the_first_hub_whole() {
        for count in 1..=8 {
            for plates in rings(count) {
                let form = Form::Signposts { first: Vec::new(), second: vec![plates] };
                for side in [0.0, 90.0, 180.0, 270.0] {
                    let away = form.clear_distance(0, count, side);
                    assert!(away >= PUSH_DISTANCE);
                    let first = Point::polar(side + 180.0, away);
                    let hub = Rect { left: first.x - HUB_RADIUS, top: first.y - HUB_RADIUS, right: first.x + HUB_RADIUS, bottom: first.y + HUB_RADIUS };
                    for cell in form.layout(Some(0), count, side + 180.0).cells {
                        assert!(space(&cell.content, &hub) >= PLATE_GAP - 1e-6, "{count} towards {side}");
                    }
                }
            }
        }
        assert_eq!(Form::Comb.clear_distance(0, 8, 90.0), clear_distance(8));
    }
}
