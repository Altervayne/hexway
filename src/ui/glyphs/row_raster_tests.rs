//! The hinted rows filled by exact pixel area: each figure clipped to every
//! pixel's square and its area taken, the bar in its colour and the brackets
//! in theirs, each pixel's coverage rounded to a level as the icon's frames
//! were made. This is the rule the icon's hinted entries follow, so the rows
//! rebuild them; the device draws the same figures as glyphs within a
//! rasteriser's difference of it.

// -- Crate Imports --
use super::logo::draw_logo;
use super::logo_rows::{Figure, row_figures, row_sides};
use crate::render::theme::Palette;
use crate::render::{LogicalRect, RenderDevice};

/// The brackets' and the bar's colours, as eight-bit red, green and blue.
const BRACKETS_RGB: [u8; 3] = [0xDD, 0x6B, 0x0D];
const BAR_RGB: [u8; 3] = [0xAC, 0x5C, 0x1A];

/// The part of `polygon` on the kept side of the line where coordinate
/// `axis` (0 across, 1 down) equals `value`.
fn clip(polygon: &[(f64, f64)], axis: usize, value: f64, keep_greater: bool) -> Vec<(f64, f64)> {
    let coordinate = |point: (f64, f64)| if axis == 0 { point.0 } else { point.1 };
    let kept = |point: (f64, f64)| if keep_greater { coordinate(point) >= value } else { coordinate(point) <= value };
    let mut result = Vec::new();
    for (index, &current) in polygon.iter().enumerate() {
        let previous = polygon[(index + polygon.len() - 1) % polygon.len()];
        if kept(current) != kept(previous) {
            let along = (value - coordinate(previous)) / (coordinate(current) - coordinate(previous));
            result.push((previous.0 + along * (current.0 - previous.0), previous.1 + along * (current.1 - previous.1)));
        }
        if kept(current) {
            result.push(current);
        }
    }
    result
}

/// The area `polygon` encloses.
fn area(polygon: &[(f64, f64)]) -> f64 {
    let twice: f64 = (0..polygon.len())
        .map(|index| {
            let (x2, y2) = polygon[index];
            let (x1, y1) = polygon[(index + polygon.len() - 1) % polygon.len()];
            x1 * y2 - x2 * y1
        })
        .sum();
    twice.abs() / 2.0
}

/// How much of each pixel of a `side` square `figures` cover, rows first.
fn coverage(figures: &[Figure], side: u32) -> Vec<f64> {
    let side = side as usize;
    let mut cells = vec![0.0; side * side];
    for figure in figures {
        for row in 0..side {
            for column in 0..side {
                let (left, top) = (column as f64, row as f64);
                let mut piece = figure.clone();
                let edges = [(0, left, true), (0, left + 1.0, false), (1, top, true), (1, top + 1.0, false)];
                for (axis, value, keep_greater) in edges {
                    if piece.len() < 3 {
                        break;
                    }
                    piece = clip(&piece, axis, value, keep_greater);
                }
                if piece.len() >= 3 {
                    cells[row * side + column] += area(&piece);
                }
            }
        }
    }
    cells
}

/// The row `side` pixels across filled by exact area: straight red, green,
/// blue and alpha per pixel, rows first, a clear pixel all zero. Panics if
/// the two inks share a pixel.
pub(super) fn exact_area_pixels(side: u32) -> Vec<[u8; 4]> {
    let (bars, brackets) = row_figures(side).expect("a hinted row");
    let (bar, bracket) = (coverage(&bars, side), coverage(&brackets, side));
    bar.iter()
        .zip(&bracket)
        .enumerate()
        .map(|(index, (&on_bar, &on_brackets))| {
            let (on_bar, on_brackets) = (on_bar.min(1.0), on_brackets.min(1.0));
            assert!(on_bar == 0.0 || on_brackets == 0.0, "the two inks meet at pixel {index} of {side}");
            let (ink, alpha) = if on_bar > 0.0 { (BAR_RGB, on_bar) } else { (BRACKETS_RGB, on_brackets) };
            match (alpha * 255.0).round_ties_even() as u8 {
                0 => [0; 4],
                level => [ink[0], ink[1], ink[2], level],
            }
        })
        .collect()
}

#[test]
fn a_square_on_the_pixel_corners_covers_each_of_four_pixels_a_quarter() {
    let square: Figure = vec![(0.5, 0.5), (1.5, 0.5), (1.5, 1.5), (0.5, 1.5)];
    assert_eq!(coverage(&[square], 2), [0.25; 4]);
    let triangle: Figure = vec![(0.0, 0.0), (2.0, 0.0), (0.0, 2.0)];
    assert_eq!(coverage(&[triangle], 2), [1.0, 0.5, 0.5, 0.0]);
    assert_eq!(area(&[(0.0, 0.0), (3.0, 0.0), (3.0, 2.0), (0.0, 2.0)]), 6.0);
}

#[test]
fn no_row_s_two_inks_ever_share_a_pixel() {
    for side in row_sides() {
        let pixels = exact_area_pixels(side);
        assert_eq!(pixels.len(), (side * side) as usize);
        let shown = pixels.iter().filter(|pixel| pixel[3] >= 128).count();
        assert!(shown > (side * side / 8) as usize, "{side}: the logo is drawn");
    }
}

#[test]
fn the_device_draws_each_row_as_the_exact_area_rule_does() {
    let device = RenderDevice::new().expect("a render device");
    for side in row_sides() {
        // At 100 percent a box of the row's side in DIPs is its pixels.
        let box_side = side as f32;
        let bounds = LogicalRect { left: 0.0, top: 0.0, right: box_side, bottom: box_side };
        let drawn = device.draw_pixels(side, 96, |context| draw_logo(context, bounds, &Palette::CORRIDOR.logo, 1.0)).expect("drawn");
        let exact = exact_area_pixels(side);
        let largest = drawn
            .bytes()
            .chunks(4)
            .zip(&exact)
            .map(|(drawn, exact)| drawn[3].abs_diff(exact[3]))
            .max()
            .expect("pixels");
        assert!(largest <= 48, "{side}: coverage differs by {largest} of 255");
    }
}
