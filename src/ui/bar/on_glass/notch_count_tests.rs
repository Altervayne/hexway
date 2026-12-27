//! The shelf's count in the notch's hexagon, in every look: its digits stand
//! in the middle at every scale, whatever they are drawn in and on.

// -- Crate Imports --
use super::notch_moves_tests::flat;
use super::notch_tests::{drawn, looks, notch};
use super::on_glass_tests::WIDTH;
use crate::locale::Catalog;
use crate::render::{DpiScale, LogicalRect, RenderDevice, ink_middle, without_text};
use crate::ui::NotchFrame;

/// The hexagon in the notch, in DIPs, about `down`.
const fn hexagon(down: f32) -> LogicalRect {
    LogicalRect { left: WIDTH as f32 / 2.0 - 12.0, top: down - 10.0, right: WIDTH as f32 / 2.0 + 12.0, bottom: down + 10.0 }
}
/// How far from the middle the digits may lie, in device pixels.
const NEAR: f32 = 0.75;

#[test]
fn the_count_stands_in_the_middle_of_the_notch_s_hexagon_in_every_look() {
    let device = RenderDevice::new().expect("a render device");
    let mut far = Vec::new();
    for (name, style, palette, glass) in looks() {
        let frame = NotchFrame { palette: &palette, glass: glass.as_deref(), tint: &[] };
        for (dpi, (files, lies)) in [96, 120, 144, 168, 192].into_iter().flat_map(|dpi| [(5, false), (99, false), (5, true), (99, true)].map(|held| (dpi, held))) {
            let notch = notch(&device, style, Catalog::english(), files);
            let (notch, down) = if lies { (flat(notch, None), 16.0) } else { (notch, 19.0) };
            let (with, [width, _]) = drawn(&device, &notch, &frame, dpi);
            let (bare, _) = without_text(|| drawn(&device, &notch, &frame, dpi));
            let zoom = dpi as f32 / 96.0;
            let shape = DpiScale::from_dots_per_inch(dpi).snap_rect(hexagon(down));
            let [left, top, right, bottom] = [shape.left, shape.top, shape.right, shape.bottom].map(|side| (side * zoom).round() as u32);
            let across = right - left;
            let changes: Vec<f32> = (0..across * (bottom - top))
                .map(|at| (((top + at / across) * width + left + at % across) * 4) as usize)
                .map(|at| (at..at + 4).map(|byte| f32::from(with[byte].abs_diff(bare[byte]))).fold(0.0, f32::max))
                .collect();
            let most = changes.iter().copied().fold(1.0, f32::max);
            let coverage: Vec<f32> = changes.iter().map(|change| change / most).collect();
            let ink = ink_middle(&coverage, across as usize).expect("digits");
            let (x, y) = (ink.x - across as f32 / 2.0, ink.y - (bottom - top) as f32 / 2.0);
            if x.abs() > NEAR || y.abs() > NEAR {
                far.push(format!("{name}, {files} at {dpi}, flat {lies}: {x:.2}, {y:.2}"));
            }
        }
    }
    assert!(far.is_empty(), "{} off centre:\n{}", far.len(), far.join("\n"));
}
