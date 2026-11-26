//! The curated surface families: each family's six exact surfaces and the
//! palette built on them. Graphite and Void sit on the dark ground beside
//! Warm; Parchment, Fog and Daylight are the light ground's.

// -- Crate Imports --
use super::super::color_math::Rgb8;
use super::super::ground::Ground;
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
pub(super) const PARCHMENT: FamilyTable = [
    Rgb8::new(0xEF, 0xEB, 0xE5),
    Rgb8::new(0xF7, 0xF4, 0xEF),
    Rgb8::new(0xE6, 0xE0, 0xD7),
    Rgb8::new(0xDA, 0xD2, 0xC6),
    Rgb8::new(0xD3, 0xCA, 0xBD),
    Rgb8::new(0xA8, 0x9C, 0x8C),
];
pub(super) const FOG: FamilyTable = [
    Rgb8::new(0xE9, 0xEC, 0xF0),
    Rgb8::new(0xF4, 0xF6, 0xF8),
    Rgb8::new(0xDE, 0xE2, 0xE8),
    Rgb8::new(0xD0, 0xD6, 0xDE),
    Rgb8::new(0xC9, 0xD0, 0xD9),
    Rgb8::new(0x92, 0x9C, 0xA8),
];
pub(super) const DAYLIGHT: FamilyTable = [
    Rgb8::new(0xFA, 0xFA, 0xF9),
    Rgb8::new(0xFF, 0xFF, 0xFF),
    Rgb8::new(0xED, 0xEB, 0xE8),
    Rgb8::new(0xE0, 0xDD, 0xD8),
    Rgb8::new(0xDA, 0xD6, 0xD0),
    Rgb8::new(0xA3, 0x9D, 0x94),
];

/// How far the meter track sits from control: toward the text on either
/// ground.
const METER_TRACK_STEP: f32 = 0.01;

/// The palette on a family's exact surfaces; the island gradient sits 1.2
/// lightness points either side of raised and the meter track one point
/// from control, toward the text.
pub(super) fn family(base: Palette, table: FamilyTable, ground: Ground) -> Palette {
    let [surface, raised, control, pressed, subtle, strong] = table;
    let step = |color: Rgb8, by: f32| color.to_hsl().shifted_lightness(by).to_rgb8();
    let meter_track = match ground {
        Ground::Dark => step(control, METER_TRACK_STEP),
        Ground::Light => step(control, -METER_TRACK_STEP),
    };
    let mut palette = Palette {
        surface_base: surface.to_color(),
        surface_raised: raised.to_color(),
        surface_control: control.to_color(),
        surface_pressed: pressed.to_color(),
        raised_top: step(raised, 0.012).to_color(),
        raised_bottom: step(raised, -0.012).to_color(),
        meter_track: meter_track.to_color(),
        stroke_subtle: subtle.to_color(),
        stroke_strong: strong.to_color(),
        ..base
    };
    plates(&mut palette, surface, ground);
    palette
}
