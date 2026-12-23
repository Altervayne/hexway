//! Whether an icon has a plate of its own: its picture fills a rounded square,
//! as most store apps' icons do, where a free-form one (a disc, a folder, a
//! letterform) leaves its corners or a side clear. Read once, as the icon is
//! uploaded.

// -- Crate Imports --
use crate::platform::ImagePixels;

/// The largest side read; icons are far smaller, and a picture past it needs
/// no plate.
const MOST_SIDE: u32 = 256;
/// A pixel at least this opaque belongs to the picture.
const OPAQUE: u8 = 200;
/// How much of the icon's side the picture spans, how much longer than the
/// other a side of it may be, and how much of its box it covers. A disc covers
/// 0.79 of its own, a square with corners a quarter of its side 0.95.
const LEAST_SPAN: f32 = 0.78;
const MOST_UNEVEN: f32 = 0.05;
const LEAST_COVER: f32 = 0.92;

/// Whether `pixels` is an icon with a plate of its own.
pub(super) fn has_plate(pixels: &ImagePixels) -> bool {
    let (width, height) = (pixels.width(), pixels.height());
    if width != height || width == 0 || width > MOST_SIDE {
        return false;
    }
    let side = width as usize;
    let (mut left, mut top, mut right, mut bottom, mut covered) = (side, side, 0, 0, 0_usize);
    for (index, pixel) in pixels.bytes().chunks_exact(4).enumerate() {
        if pixel[3] < OPAQUE {
            continue;
        }
        let (column, row) = (index % side, index / side);
        (left, right) = (left.min(column), right.max(column + 1));
        (top, bottom) = (top.min(row), bottom.max(row + 1));
        covered += 1;
    }
    if covered == 0 {
        return false;
    }
    let (across, down) = ((right - left) as f32, (bottom - top) as f32);
    let whole = side as f32;
    across.min(down) >= whole * LEAST_SPAN
        && (across - down).abs() <= whole * MOST_UNEVEN
        && covered as f32 >= across * down * LEAST_COVER
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::has_plate;
    use crate::platform::ImagePixels;

    /// An icon `side` pixels across, opaque where `inside` says of a point
    /// from its centre, in halves of its side.
    fn icon(side: u32, inside: impl Fn(f32, f32) -> bool) -> ImagePixels {
        let at = |pixel: u32| (pixel as f32 + 0.5) / side as f32 * 2.0 - 1.0;
        let bytes = (0..side * side)
            .flat_map(|index| [0, 0, 0, if inside(at(index % side), at(index / side)) { 255 } else { 0 }])
            .collect();
        ImagePixels::new(side, side, bytes).expect("a whole icon")
    }

    /// A square reaching `reach` from the centre with corners of `radius`.
    fn square(reach: f32, radius: f32) -> impl Fn(f32, f32) -> bool {
        move |x, y| {
            let (across, down) = ((x.abs() - (reach - radius)).max(0.0), (y.abs() - (reach - radius)).max(0.0));
            across.hypot(down) <= radius
        }
    }

    #[test]
    fn a_rounded_square_has_a_plate_and_a_free_form_does_not() {
        for side in [40, 48, 60, 72, 96] {
            assert!(has_plate(&icon(side, square(1.0, 0.0))), "{side}: a full square");
            assert!(has_plate(&icon(side, square(1.0, 0.5))), "{side}: rounded by a quarter");
            assert!(has_plate(&icon(side, square(0.84, 0.3))), "{side}: standing in a little");
            assert!(!has_plate(&icon(side, |x, y| x.hypot(y) <= 1.0)), "{side}: a disc");
            assert!(!has_plate(&icon(side, |x, y| x.abs() <= 0.95 && y.abs() <= 0.7)), "{side}: a folder");
            assert!(!has_plate(&icon(side, |x, y| x.abs() + y.abs() <= 1.0)), "{side}: a diamond");
            assert!(!has_plate(&icon(side, square(0.5, 0.1))), "{side}: a small square in a large box");
            assert!(!has_plate(&icon(side, |_, _| false)), "{side}: nothing");
        }
    }
}
