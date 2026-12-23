//! Which slot a pointer aims at: direction only, at any distance, with the hub
//! as the dead zone.

// -- Crate Imports --
use super::geometry::Point;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Aim {
    Hub,
    Slot(usize),
}

/// The aim of `point` on a ring of `count` slots centred on `centre`, the first
/// slot at `from`. Nearer than `dead` aims at the hub. A point on the line
/// between two slots aims at the clockwise one.
pub(crate) fn aim(centre: Point, point: Point, count: usize, from: f64, dead: f64) -> Aim {
    if count == 0 || centre.distance_to(point) < dead {
        return Aim::Hub;
    }
    let turned = (centre.angle_to(point) - from).rem_euclid(360.0);
    Aim::Slot((turned / (360.0 / count as f64)).round() as usize % count)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::geometry::{HUB_RADIUS, slot_angle};
    use super::*;

    const CENTRE: Point = Point::new(-500.0, 300.0);

    fn at(angle: f64, radius: f64, count: usize, from: f64) -> Aim {
        aim(CENTRE, CENTRE + Point::polar(angle, radius), count, from, HUB_RADIUS)
    }

    #[test]
    fn each_slot_boundary_splits_two_neighbours() {
        for count in 1..=8 {
            let span = 360.0 / count as f64;
            for from in [0.0, 137.0] {
                for index in 0..count {
                    let edge = slot_angle(index, count, from) + span / 2.0;
                    assert_eq!(at(edge - 0.01, 90.0, count, from), Aim::Slot(index), "{count} from {from}");
                    assert_eq!(at(edge + 0.01, 90.0, count, from), Aim::Slot((index + 1) % count), "{count} from {from}");
                }
            }
        }
    }

    #[test]
    fn a_point_on_a_boundary_aims_clockwise() {
        assert_eq!(aim(CENTRE, CENTRE + Point::new(60.0, -60.0), 4, 0.0, HUB_RADIUS), Aim::Slot(1));
    }

    #[test]
    fn the_hub_is_the_dead_zone_and_distance_has_no_outer_limit() {
        assert_eq!(at(90.0, 33.9, 4, 0.0), Aim::Hub);
        assert_eq!(at(90.0, 34.001, 4, 0.0), Aim::Slot(1));
        assert_eq!(at(90.0, 10_000.0, 4, 0.0), Aim::Slot(1));
        assert_eq!(at(90.0, 90.0, 0, 0.0), Aim::Hub);
    }
}
