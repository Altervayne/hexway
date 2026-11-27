//! How alike two frames are, on their luma: PSNR, and SSIM as the mean of
//! the index over 8 x 8 windows side by side (no overlap, no weighting),
//! with the usual constants for 8-bit values. Luma is BT.709's, from BGRA,
//! the alpha byte ignored.

/// A window's side, for SSIM.
const WINDOW: usize = 8;
/// SSIM's constants: (0.01 x 255)^2 and (0.03 x 255)^2.
const C1: f64 = 6.5025;
const C2: f64 = 58.5225;

/// The luma of each pixel of `area` in a BGRA frame `width` pixels across.
pub(super) fn luma(bgra: &[u8], width: u32, area: super::Area) -> Vec<f32> {
    let mut plane = Vec::with_capacity(area.pixels() as usize);
    for row in area.top..area.top + area.height {
        let start = (row as usize * width as usize + area.left as usize) * 4;
        for pixel in bgra[start..start + area.width as usize * 4].chunks_exact(4) {
            let (blue, green, red) = (f32::from(pixel[0]), f32::from(pixel[1]), f32::from(pixel[2]));
            plane.push(0.2126 * red + 0.7152 * green + 0.0722 * blue);
        }
    }
    plane
}

/// The peak signal-to-noise ratio of `b` against `a`, in decibels; infinite
/// for equal planes.
pub(super) fn psnr(a: &[f32], b: &[f32]) -> f64 {
    let squared: f64 = a.iter().zip(b).map(|(a, b)| f64::from(a - b).powi(2)).sum();
    let mean = squared / a.len().max(1) as f64;
    if mean == 0.0 { f64::INFINITY } else { 10.0 * (255.0 * 255.0 / mean).log10() }
}

/// The structural similarity of planes `a` and `b`, `width` pixels across:
/// 1 for equal planes. A plane smaller than one window counts as one.
pub(super) fn ssim(a: &[f32], b: &[f32], width: usize) -> f64 {
    let height = a.len() / width.max(1);
    let (mut sum, mut windows) = (0.0, 0usize);
    for top in (0..height.saturating_sub(WINDOW - 1)).step_by(WINDOW) {
        for left in (0..width.saturating_sub(WINDOW - 1)).step_by(WINDOW) {
            let at = |row: usize, column: usize| (top + row) * width + left + column;
            let cells = (0..WINDOW).flat_map(|row| (0..WINDOW).map(move |column| (row, column)));
            let (mut mean_a, mut mean_b) = (0.0, 0.0);
            for (row, column) in cells.clone() {
                mean_a += f64::from(a[at(row, column)]);
                mean_b += f64::from(b[at(row, column)]);
            }
            let count = (WINDOW * WINDOW) as f64;
            (mean_a, mean_b) = (mean_a / count, mean_b / count);
            let (mut variance_a, mut variance_b, mut covariance) = (0.0, 0.0, 0.0);
            for (row, column) in cells {
                let (da, db) = (f64::from(a[at(row, column)]) - mean_a, f64::from(b[at(row, column)]) - mean_b);
                (variance_a, variance_b, covariance) = (variance_a + da * da, variance_b + db * db, covariance + da * db);
            }
            let divisor = count - 1.0;
            let (variance_a, variance_b, covariance) = (variance_a / divisor, variance_b / divisor, covariance / divisor);
            sum += ((2.0 * mean_a * mean_b + C1) * (2.0 * covariance + C2))
                / ((mean_a * mean_a + mean_b * mean_b + C1) * (variance_a + variance_b + C2));
            windows += 1;
        }
    }
    if windows == 0 { 1.0 } else { sum / windows as f64 }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::Area;
    use super::{luma, psnr, ssim};

    /// A plane 16 pixels across and 16 down, each pixel from `value`.
    fn plane(value: impl Fn(usize, usize) -> f32) -> Vec<f32> {
        (0..16).flat_map(|row| (0..16).map(move |column| (row, column))).map(|(row, column)| value(row, column)).collect()
    }

    #[test]
    fn equal_planes_are_perfectly_alike() {
        let a = plane(|row, column| ((row * 16 + column) % 251) as f32);
        assert_eq!(psnr(&a, &a), f64::INFINITY);
        assert!((ssim(&a, &a, 16) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn psnr_follows_the_mean_squared_error() {
        let a = plane(|_, _| 100.0);
        let b = plane(|_, _| 110.0);
        let expected = 10.0 * (255.0f64 * 255.0 / 100.0).log10();
        assert!((psnr(&a, &b) - expected).abs() < 1e-9, "a difference of 10 everywhere is a mean square of 100");
    }

    #[test]
    fn a_changed_structure_lowers_ssim_more_than_a_small_shift_in_level() {
        let a = plane(|row, column| if (row + column) % 2 == 0 { 40.0 } else { 200.0 });
        let brighter = plane(|row, column| if (row + column) % 2 == 0 { 44.0 } else { 204.0 });
        let flat = plane(|_, _| 120.0);
        let (shifted, flattened) = (ssim(&a, &brighter, 16), ssim(&a, &flat, 16));
        assert!(shifted > 0.99, "a level shift keeps the structure: {shifted}");
        assert!(flattened < 0.1, "a flat plane has none of it: {flattened}");
    }

    #[test]
    fn luma_reads_only_the_area_and_weighs_green_most() {
        let mut bgra = vec![0u8; 3 * 2 * 4];
        bgra[4..8].copy_from_slice(&[0, 255, 0, 0]);
        bgra[20..24].copy_from_slice(&[255, 0, 0, 7]);
        let plane = luma(&bgra, 3, Area { left: 1, top: 0, width: 2, height: 2 });
        assert_eq!(plane.len(), 4);
        assert!((plane[0] - 0.7152 * 255.0).abs() < 1e-3, "pure green");
        assert!((plane[3] - 0.0722 * 255.0).abs() < 1e-3, "pure blue, its alpha ignored");
        assert_eq!(plane[1], 0.0);
    }
}
