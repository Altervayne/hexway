//! Thinning a freehand stroke when the pen lifts: Ramer-Douglas-Peucker keeps
//! the points that bend the line by more than a tolerance and drops the rest.
//! The ends always stay. A stroke still over the point cap is thinned again at
//! a wider tolerance, so the cap never cuts a stroke short.

// -- Crate Imports --
use super::limits::MAX_STROKE_POINTS;
use super::still::StillPoint;

/// How far, in still pixels, a dropped point may lie from the thinned line.
pub const TOLERANCE: f32 = 0.5;

/// The stroke thinned to `tolerance`, then to at most `cap` points.
pub fn simplify(points: &[StillPoint], tolerance: f32, cap: usize) -> Vec<StillPoint> {
    let cap = cap.max(2);
    let mut kept = thin(points, tolerance);
    let mut wider = tolerance.max(0.01);
    // Doubling reaches any cap well inside this many rounds; the even pick after it is the net.
    for _ in 0..32 {
        if kept.len() <= cap {
            break;
        }
        wider *= 2.0;
        kept = thin(points, wider);
    }
    if kept.len() <= cap { kept } else { even_pick(&kept, cap) }
}

/// A pen stroke as the document keeps it.
pub fn simplify_stroke(points: &[StillPoint]) -> Vec<StillPoint> {
    simplify(points, TOLERANCE, MAX_STROKE_POINTS)
}

fn thin(points: &[StillPoint], tolerance: f32) -> Vec<StillPoint> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut spans = vec![(0, points.len() - 1)];
    while let Some((first, last)) = spans.pop() {
        let mut farthest = (0.0f32, first);
        for index in first + 1..last {
            let distance = distance_to_line(points[index], points[first], points[last]);
            if distance > farthest.0 {
                farthest = (distance, index);
            }
        }
        if farthest.0 > tolerance {
            keep[farthest.1] = true;
            spans.push((first, farthest.1));
            spans.push((farthest.1, last));
        }
    }
    points.iter().zip(keep).filter_map(|(point, kept)| kept.then_some(*point)).collect()
}

fn even_pick(points: &[StillPoint], cap: usize) -> Vec<StillPoint> {
    let last = points.len() - 1;
    (0..cap).map(|slot| points[slot * last / (cap - 1)]).collect()
}

/// The distance from `point` to the segment `start` to `end`.
pub fn distance_to_line(point: StillPoint, start: StillPoint, end: StillPoint) -> f32 {
    let (run_x, run_y) = (end.x - start.x, end.y - start.y);
    let length_squared = run_x * run_x + run_y * run_y;
    let along = if length_squared == 0.0 { 0.0 } else { (((point.x - start.x) * run_x + (point.y - start.y) * run_y) / length_squared).clamp(0.0, 1.0) };
    let (nearest_x, nearest_y) = (start.x + along * run_x, start.y + along * run_y);
    (point.x - nearest_x).hypot(point.y - nearest_y)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{simplify, simplify_stroke};
    use crate::screen_tools::snap::editor::limits::MAX_STROKE_POINTS;
    use crate::screen_tools::snap::editor::still::StillPoint;

    fn point(x: f32, y: f32) -> StillPoint {
        StillPoint { x, y }
    }

    #[test]
    fn the_ends_stay_and_a_straight_run_loses_its_middle() {
        let line: Vec<StillPoint> = (0..50).map(|step| point(step as f32, 2.0 * step as f32)).collect();
        assert_eq!(simplify_stroke(&line), vec![line[0], line[49]]);
        assert_eq!(simplify_stroke(&[point(1.0, 1.0)]), vec![point(1.0, 1.0)]);
        assert!(simplify_stroke(&[]).is_empty());
    }

    #[test]
    fn a_bend_over_the_tolerance_stays_and_one_under_it_goes() {
        let sharp = [point(0.0, 0.0), point(10.0, 3.0), point(20.0, 0.0)];
        assert_eq!(simplify(&sharp, 0.5, 100), sharp.to_vec());
        let shallow = [point(0.0, 0.0), point(10.0, 0.3), point(20.0, 0.0)];
        assert_eq!(simplify(&shallow, 0.5, 100), vec![shallow[0], shallow[2]]);
    }

    #[test]
    fn a_long_wavy_stroke_ends_within_the_cap_with_both_ends() {
        let wave: Vec<StillPoint> = (0..20_000).map(|step| point(step as f32 * 0.7, (step as f32 * 0.9).sin() * 40.0)).collect();
        let thinned = simplify_stroke(&wave);
        assert!(thinned.len() <= MAX_STROKE_POINTS);
        assert_eq!((thinned[0], thinned[thinned.len() - 1]), (wave[0], wave[19_999]));
        let tight = simplify(&wave, 0.5, 10);
        assert!((2..=10).contains(&tight.len()));
        assert_eq!((tight[0], tight[tight.len() - 1]), (wave[0], wave[19_999]));
    }
}
