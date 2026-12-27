//! Where the ink of a drawn picture lies, to a part of a pixel, for the
//! tests that measure a text against the shape it stands in.

// -- Crate Imports --
use super::geometry::LogicalPoint;

/// Coverage under which a pixel at the rim of the ink counts as empty.
const FAINT: f32 = 0.15;

/// The middle of the ink in a picture `width` pixels wide, in pixels, each
/// `coverage` between none and full. The rows and columns at its rim count
/// for as much of them as is covered. `None` for a picture with no ink.
pub fn ink_middle(coverage: &[f32], width: usize) -> Option<LogicalPoint> {
    let rows: Vec<f32> = coverage.chunks_exact(width).map(|row| row.iter().copied().fold(0.0, f32::max)).collect();
    let columns: Vec<f32> = (0..width).map(|x| coverage.iter().skip(x).step_by(width).copied().fold(0.0, f32::max)).collect();
    Some(LogicalPoint { x: middle(&columns)?, y: middle(&rows)? })
}

/// The middle of `line` from the first covered place to the last.
fn middle(line: &[f32]) -> Option<f32> {
    let first = line.iter().position(|covered| *covered > FAINT)?;
    let last = line.iter().rposition(|covered| *covered > FAINT)?;
    Some((first as f32 + 1.0 - line[first] + last as f32 + line[last]) / 2.0)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LogicalPoint, ink_middle};

    #[test]
    fn the_middle_counts_a_half_covered_rim_for_half() {
        let row = [0.0, 0.5, 1.0, 1.0, 0.0];
        let picture = [[0.0; 5], row, row].concat();
        assert_eq!(ink_middle(&picture, 5), Some(LogicalPoint { x: 2.75, y: 2.0 }));
        assert_eq!(ink_middle(&[0.1; 6], 3), None);
    }
}
