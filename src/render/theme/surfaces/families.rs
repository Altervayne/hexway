//! The curated surface families: each family's six exact surfaces and the
//! palette built on them.

// -- Crate Imports --
use super::super::color_math::Rgb8;
use super::super::palette::Palette;
use super::plates;

/// A family's six exact surfaces: base, raised, control, pressed, and the
/// subtle and strong strokes.
pub(super) type FamilyTable = [Rgb8; 6];

pub(super) const GRAPHITE: FamilyTable = [
    Rgb8::new(0x10, 0x12, 0x16),
    Rgb8::new(0x16, 0x1A, 0x1F),
    Rgb8::new(0x1F, 0x24, 0x2B),
    Rgb8::new(0x29, 0x30, 0x3A),
    Rgb8::new(0x32, 0x3A, 0x44),
    Rgb8::new(0x4A, 0x55, 0x62),
];
pub(super) const VOID: FamilyTable = [
    Rgb8::new(0x00, 0x00, 0x00),
    Rgb8::new(0x0C, 0x0B, 0x0A),
    Rgb8::new(0x1A, 0x18, 0x15),
    Rgb8::new(0x24, 0x21, 0x1D),
    Rgb8::new(0x2E, 0x2A, 0x25),
    Rgb8::new(0x48, 0x42, 0x3A),
];

/// The palette on a family's exact surfaces; the island gradient sits 1.2
/// lightness points either side of raised and the meter track one above
/// control.
pub(super) fn family(base: Palette, table: FamilyTable) -> Palette {
    let [surface, raised, control, pressed, subtle, strong] = table;
    let step = |color: Rgb8, by: f32| color.to_hsl().shifted_lightness(by).to_rgb8();
    let mut palette = Palette {
        surface_base: surface.to_color(),
        surface_raised: raised.to_color(),
        surface_control: control.to_color(),
        surface_pressed: pressed.to_color(),
        raised_top: step(raised, 0.012).to_color(),
        raised_bottom: step(raised, -0.012).to_color(),
        meter_track: step(control, 0.01).to_color(),
        stroke_subtle: subtle.to_color(),
        stroke_strong: strong.to_color(),
        ..base
    };
    plates(&mut palette, surface);
    palette
}
