//! The line drawn offscreen, at two scales on both themes: where it stands, how
//! long it is, and the hexagon over it.

// -- Crate Imports --
use super::{DOCK_LINE_AWAY, DOCK_LINE_BAND, DockLine, draw_dock_line};
use crate::render::RenderDevice;
use crate::render::theme::Palette;
use crate::ui::bar::CallKind;

const WIDTH: f32 = 600.0;

fn away() -> DockLine {
    DockLine {
        line: Some((WIDTH / 2.0, DOCK_LINE_AWAY)),
        opacity: 1.0,
        call_opacity: 1.0,
        calls: Vec::new(),
        hop: 0.0,
        contrast: false,
        on_glass: false,
    }
}

/// The opacity drawn at each pixel of row `up` from the foot, 1 being the last.
fn row(device: &RenderDevice, palette: &Palette, line: &DockLine, percent: u32, up: u32) -> Vec<u8> {
    let (width, height) = (WIDTH as u32 * percent / 100, DOCK_LINE_BAND as u32 * percent / 100);
    let drawn = device.draw_pixels_at((width, height), 96 * percent / 100, |context| draw_dock_line(context, palette, line));
    let drawn = drawn.expect("drawn");
    let from = ((height - up) * width * 4) as usize;
    drawn.bytes()[from..from + width as usize * 4].iter().skip(3).step_by(4).copied().collect()
}

/// How many pixels show in `row`.
fn seen(row: &[u8]) -> f32 {
    row.iter().filter(|alpha| **alpha > 0).count() as f32
}

#[test]
fn the_line_is_240_long_on_the_last_rows_and_as_long_as_asked_when_it_grows() {
    let device = RenderDevice::new().expect("a render device");
    for palette in [Palette::CORRIDOR, Palette::CORRIDOR_LIGHT] {
        for percent in [100, 150] {
            let scale = percent as f32 / 100.0;
            for length in [DOCK_LINE_AWAY, 420.0] {
                let line = DockLine { line: Some((WIDTH / 2.0, length)), ..away() };
                let last = row(&device, &palette, &line, percent, 1);
                assert!((seen(&last) - length * scale).abs() <= 6.0 * scale, "{percent} {length}: {}", seen(&last));
                let middle = last.len() / 2;
                assert!(last[middle] > 250, "solid in the middle");
                assert!(last[middle - (length * scale * 0.45) as usize] < 140, "faded at its end");
            }
            let above = (8.0 * scale) as u32;
            assert_eq!(seen(&row(&device, &palette, &away(), percent, above)), 0.0, "three high");
        }
    }
}

#[test]
fn a_call_stands_over_the_line_where_its_icon_will_be_and_rises_as_it_hops() {
    let device = RenderDevice::new().expect("a render device");
    let palette = Palette::CORRIDOR;
    let called = DockLine { calls: vec![(380.0, CallKind::Attention)], ..away() };
    let at = |line: &DockLine, up| {
        let row = row(&device, &palette, line, 100, up);
        (row[380], seen(&row))
    };
    let (alpha, wide) = at(&called, 10);
    assert!(alpha > 250 && (10.0..=15.0).contains(&wide), "{alpha} {wide}");
    let hopped = DockLine { hop: 14.0, ..called.clone() };
    assert_eq!(at(&hopped, 10).1, 0.0);
    assert!(at(&hopped, 24).0 > 250);
    let alone = DockLine { line: None, ..called };
    assert_eq!(at(&alone, 1).1, 0.0, "no line, the call still shows");
    assert!(at(&alone, 10).0 > 250);
}

#[test]
fn a_contrast_theme_takes_the_ink_and_an_unseen_line_draws_nothing() {
    let device = RenderDevice::new().expect("a render device");
    let palette = Palette::CORRIDOR;
    let middle = |line: &DockLine| {
        let drawn = device.draw_pixels_at((600, 32), 96, |context| draw_dock_line(context, &palette, line)).expect("drawn");
        let at = (31 * 600 + 300) * 4;
        <[u8; 4]>::try_from(&drawn.bytes()[at..at + 4]).expect("a pixel")
    };
    let near = |pixel: [u8; 4], color: crate::render::Color| {
        [color.blue, color.green, color.red].iter().zip(pixel).all(|(part, byte)| (part * 255.0 - f32::from(byte)).abs() < 3.0)
    };
    assert!(near(middle(&away()), palette.accent));
    assert!(near(middle(&DockLine { contrast: true, ..away() }), palette.text_primary));
    assert_eq!(middle(&DockLine { opacity: 0.0, ..away() }), [0; 4]);
}
