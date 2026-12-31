//! How the dock's row grows under the pointer: an icon is 72 at the pointer
//! and falls back to its own size 150 along the row, on a cosine. Every edge
//! of the row goes through the integral of that curve, so cells stretch
//! without ever overlapping and whatever the pointer rests on stays under it.
//! A row without the room for that grows less, all along it, so that its plate
//! ends at the screen's side at most.
//! The growth eases in and out; the row's layout stays the one at rest.

// -- Std Imports --
use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::metrics::{BACK_REACH, EDGE_GAP, FOOT, IconStep, tile_rect};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::bar::layout::{BarLayout, Container, ContainerKind, PlacedElement, Separator};

/// An icon's side at the pointer.
pub(in crate::ui) const GROWN: f32 = 72.0;
/// How far from the screen's edge a grown icon reaches.
pub const DOCK_REACH: f32 = EDGE_GAP + FOOT + GROWN;
/// How far from the pointer icons grow.
pub(super) const REACH: f32 = 150.0;
/// How long the growth takes to come, and to go.
const EASING: Duration = Duration::from_millis(140);

// #########
// # Curve #
// #########

/// A dock's row at rest, as the growth reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Row {
    pub(super) plate: LogicalRect,
    pub(super) step: IconStep,
    /// The bar's length, along which the grown row stays.
    pub(super) length: f32,
}

impl Row {
    /// The row of `layout` on a bar `length` long, whose ends stay its own
    /// under a spread plate; none without a plate.
    pub(super) fn of(layout: &BarLayout, length: f32) -> Option<Row> {
        layout.dock_plate().map(|(plate, step)| {
            let (left, right) = layout.group.map_or((plate.left, plate.right), |row| (row.start, row.start + row.length));
            Row { plate: LogicalRect { left, right, ..plate }, step, length }
        })
    }

    /// The most an icon under a pointer at `at` grows, past its size at rest:
    /// what is whole at `GROWN`, or as much as leaves both ends on the bar.
    pub(super) fn most_growth(self, at: f32) -> f32 {
        let within = |room: f32, end: f32| {
            let push = spread((at - end).abs());
            if push > 0.0 { room.max(0.0) / push } else { f32::INFINITY }
        };
        let whole = GROWN / self.step.icon() - 1.0;
        whole.min(within(self.plate.left, self.plate.left)).min(within(self.length - self.plate.right, self.plate.right))
    }
}

/// How far the growth, for each part of it, pushes away what rests `distance`
/// from the pointer: the curve's integral.
fn spread(distance: f32) -> f32 {
    let inside = distance.min(REACH);
    inside / 2.0 + REACH / TAU * (PI * inside / REACH).sin()
}

/// The growth along a row, centred on the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lens {
    /// Where the pointer is along the row at rest.
    at: f32,
    /// How much larger than at rest an icon is there: 0.5 is half as large
    /// again.
    grow: f32,
}

impl Lens {
    /// The lens over `row`, `progress` of the way in, at `at` or the row's end
    /// nearest to it.
    pub(super) fn over(at: f32, row: Row, progress: f32) -> Lens {
        let at = at.clamp(row.plate.left, row.plate.right);
        let eased = progress * progress * (3.0 - 2.0 * progress);
        Lens { at, grow: row.most_growth(at) * eased }
    }

    /// Where what rests at `along` shows.
    pub(super) fn place(self, along: f32) -> f32 {
        let offset = along - self.at;
        along + (self.grow * spread(offset.abs())).copysign(offset)
    }

    /// `rest`, a dock's layout, as it shows through the lens: its plate, its
    /// lines and its columns stretched along the row, each column up
    /// to what stands behind its icon. Heights and what stands in the foot stay.
    pub(super) fn show(self, rest: &BarLayout) -> BarLayout {
        let stretched = |rect: LogicalRect| LogicalRect { left: self.place(rect.left), right: self.place(rect.right), ..rect };
        let column = |element: &PlacedElement| {
            let mut visual = stretched(element.visual);
            if let Some(Container { kind: ContainerKind::DockPlate(dock), .. }) = rest.containers.get(element.container) {
                visual.top = visual.top.min(tile_rect(visual, dock.step).top - BACK_REACH);
            }
            PlacedElement { visual, hit: element.hit.map(stretched), ..*element }
        };
        BarLayout {
            containers: rest.containers.iter().map(|container| Container { bounds: stretched(container.bounds), ..*container }).collect(),
            separators: rest
                .separators
                .iter()
                .map(|line| Separator { center: LogicalPoint { x: self.place(line.center.x), ..line.center }, ..*line })
                .collect(),
            elements: rest.elements.iter().map(column).collect(),
            ..rest.clone()
        }
    }
}

// ########
// # Ease #
// ########

/// How far in the growth is, or the spread, and which way it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ease {
    from: f32,
    /// When it left `from`; it stands there while there is none.
    since: Option<Instant>,
    grows: bool,
    /// How long the whole way takes.
    takes: Duration,
}

impl Default for Ease {
    fn default() -> Ease {
        Ease::standing(0.0)
    }
}

impl Ease {
    /// Standing at `progress` until it is sent somewhere.
    pub(super) fn standing(progress: f32) -> Ease {
        Ease { from: progress, since: None, grows: false, takes: EASING }
    }

    /// The same, the whole way in `takes`.
    pub(super) fn taking(self, takes: Duration) -> Ease {
        Ease { takes, ..self }
    }

    /// From 0 at rest to 1 fully grown.
    pub(super) fn progress(self, now: Instant) -> f32 {
        let Some(since) = self.since else {
            return self.from;
        };
        let run = now.saturating_duration_since(since).as_secs_f32() / self.takes.as_secs_f32();
        (if self.grows { self.from + run } else { self.from - run }).clamp(0.0, 1.0)
    }

    /// Send it in or out from where it is; the way it already goes changes
    /// nothing.
    pub(super) fn head(&mut self, grows: bool, now: Instant) {
        if self.since.is_none() || self.grows != grows {
            *self = Ease { from: self.progress(now), since: Some(now), grows, ..*self };
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Ease, GROWN, Lens, REACH, Row};
    use crate::render::LogicalRect;
    use crate::ui::bar::dock::IconStep;
    use std::time::{Duration, Instant};

    /// A row from `left` to `right` on a bar 1200 long.
    fn row(step: IconStep, left: f32, right: f32) -> Row {
        Row { plate: LogicalRect { left, top: 50.0, right, bottom: 120.0 }, step, length: 1200.0 }
    }

    #[test]
    fn a_row_without_the_room_grows_as_far_as_the_nearer_end_lets_it_and_no_further() {
        for step in IconStep::ALL {
            let whole = GROWN / step.icon() - 1.0;
            for (left, right) in [(16.0, 1184.0), (40.0, 1190.0), (0.0, 1200.0), (100.0, 1000.0), (500.0, 700.0)] {
                let row = row(step, left, right);
                for at in (left as i32..=right as i32).step_by(7).map(|at| at as f32) {
                    let lens = Lens::over(at, row, 1.0);
                    let ends = (lens.place(left), lens.place(right));
                    assert!(ends.0 >= -1e-2 && ends.1 <= 1200.0 + 1e-2, "{step:?} {left}..{right} at {at}: {ends:?}");
                    let touches = ends.0 < 0.01 || ends.1 > 1199.99;
                    assert!(touches || (row.most_growth(at) - whole).abs() < 1e-4, "{step:?} {left}..{right} at {at}: it had more room");
                    assert!((lens.place(at) - at).abs() < 1e-3);
                }
            }
            let middle = row(step, 16.0, 1184.0).most_growth(600.0);
            assert!((middle - 16.0 / 75.0).abs() < 1e-4, "{step:?}: {middle}");
            assert_eq!(row(step, 0.0, 1200.0).most_growth(600.0), 0.0, "no room at all");
        }
    }

    #[test]
    fn the_curve_is_the_largest_at_the_pointer_and_over_at_its_reach_alike_on_both_sides() {
        for step in IconStep::ALL {
            let lens = Lens::over(500.0, row(step, 300.0, 900.0), 1.0);
            let side = |along: f32| (lens.place(along + 0.5) - lens.place(along - 0.5)) * step.icon();
            assert!((side(500.0) - GROWN).abs() < 0.05, "{step:?}: {}", side(500.0));
            for past in [REACH + 1.0, REACH * 2.0] {
                assert!((side(500.0 + past) - step.icon()).abs() < 0.05, "{step:?}: its own size past the reach");
            }
            // Half way out the cosine is half way down.
            assert!((side(500.0 + REACH / 2.0) - (GROWN + step.icon()) / 2.0).abs() < 0.05, "{step:?}");
            for offset in [0.0, 1.0, 37.5, 75.0, 149.0, 150.0, 400.0] {
                let (right, left) = (lens.place(500.0 + offset) - 500.0, 500.0 - lens.place(500.0 - offset));
                assert!((right - left).abs() < 1e-3, "{step:?} at {offset}: {right} {left}");
            }
            let ends = (GROWN / step.icon() - 1.0) * REACH / 2.0;
            assert!((lens.place(500.0 + REACH) - 500.0 - REACH - ends).abs() < 1e-3, "{step:?}: the ends move by the whole of it");
            assert_eq!(lens.place(500.0), 500.0, "what is under the pointer stays");
        }
    }

    #[test]
    fn places_keep_their_order_and_nothing_moves_before_the_growth_begins() {
        for step in IconStep::ALL {
            for progress in [0.0, 0.1, 0.5, 0.9, 1.0] {
                let lens = Lens::over(311.0, row(step, 200.0, 1000.0), progress);
                let places: Vec<f32> = (0..1200).map(|along| lens.place(along as f32 / 2.0)).collect();
                assert!(places.windows(2).all(|pair| pair[1] - pair[0] >= 0.499), "{step:?} {progress}");
            }
            let rest = Lens::over(311.0, row(step, 200.0, 1000.0), 0.0);
            assert!([0.0, 100.0, 311.0, 400.0].iter().all(|along| rest.place(*along) == *along));
        }
    }

    #[test]
    fn the_growth_takes_its_time_each_way_and_turns_round_where_it_is() {
        let start = Instant::now();
        let after = |milliseconds: u64| start + Duration::from_millis(milliseconds);
        let mut ease = Ease::default();
        assert_eq!(ease.progress(after(500)), 0.0, "at rest until it is sent");
        ease.head(true, start);
        assert!((ease.progress(after(70)) - 0.5).abs() < 1e-4);
        assert_eq!((ease.progress(after(140)), ease.progress(after(900))), (1.0, 1.0));
        ease.head(true, after(70));
        assert!((ease.progress(after(105)) - 0.75).abs() < 1e-4, "sent again: no restart");
        ease.head(false, after(105));
        assert!((ease.progress(after(105)) - 0.75).abs() < 1e-4, "no jump");
        assert!((ease.progress(after(140)) - 0.5).abs() < 1e-4);
        assert_eq!(ease.progress(after(210)), 0.0);
    }
}
