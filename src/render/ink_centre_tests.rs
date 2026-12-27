//! A count or a letter in a shape stands in its middle: the ink of each
//! text, in the style and the box it is drawn in, measured at every scale. A
//! tail or an accent reaches out of the middle on purpose, so none is here.

// -- Crate Imports --
use super::{Color, DpiScale, LogicalRect, RenderDevice, TextStyle, ink_middle};

/// The scales measured, in dots per inch: 100 to 200 percent.
const SCALES: [u32; 5] = [96, 120, 144, 168, 192];
/// The picture's side, in pixels.
const SIDE: u32 = 200;
/// How far from the middle the ink may lie, in device pixels. The baseline
/// falls on a whole pixel, half a pixel away at most, and the rim of a
/// letter is drawn no finer than a part of one.
const NEAR: f32 = 0.75;

const COUNTS: &[&str] = &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "42", "99"];
const MORE: &[&str] = &["+3", "+12", "+99"];
const INITIALS: &[&str] = &["A", "C", "E", "G", "M", "P", "S", "W", "7"];
const PAIRS: &[&str] = &["A", "DE", "WK"];

/// What stands in a shape: where, its style, its box, and its texts.
type Case = (&'static str, TextStyle, (f32, f32), &'static [&'static str]);

const CASES: [Case; 18] = [
    ("the notch's cell", TextStyle::CaptionStrong, (24.0, 20.0), COUNTS),
    ("a hive's hexagon", TextStyle::Label, (26.0, 22.0), PAIRS),
    ("a hive's hexagon in Settings", TextStyle::Label, (24.0, 21.0), PAIRS),
    ("a hive's count", TextStyle::Readout, (22.0, 12.0), &["3", "12"]),
    ("the overflow button", TextStyle::BarValue, (40.0, 40.0), MORE),
    ("the small overflow button", TextStyle::CaptionStrong, (28.0, 28.0), MORE),
    ("a member row's icon", TextStyle::Label, (16.0, 16.0), INITIALS),
    ("a small icon", TextStyle::CaptionStrong, (16.0, 16.0), INITIALS),
    ("an icon", TextStyle::CaptionStrong, (24.0, 24.0), INITIALS),
    ("a tile's icon", TextStyle::BodyStrong, (32.0, 32.0), INITIALS),
    ("a dock's tile", TextStyle::BodyStrong, (48.0, 48.0), INITIALS),
    ("a clipboard item's app", TextStyle::Label, (18.0, 14.0), INITIALS),
    ("a step's badge", TextStyle::Label, (24.0, 20.0), &["01", "02", "10", "12"]),
    ("a group's chip", TextStyle::Label, (28.0, 18.0), MORE),
    ("Start's badge", TextStyle::Label, (24.0, 16.0), &["1", "3", "12", "99+"]),
    ("a second colour's mark", TextStyle::Label, (24.0, 16.0), &["B"]),
    ("a small avatar", TextStyle::CaptionStrong, (28.0, 24.0), PAIRS),
    ("a large avatar", TextStyle::NameStacked, (56.0, 24.0), PAIRS),
];

/// How the text of a case is drawn.
#[derive(Clone, Copy)]
enum Drawn {
    Ink,
    Grown,
}

/// How far the ink of `text` lies from the middle of its box as a shape in it
/// is drawn, on whole pixels, in device pixels. The box's top left corner is
/// at `at` on both axes.
fn off_centre(device: &RenderDevice, dpi: u32, (style, size, at): (TextStyle, (f32, f32), f32), text: &str, drawn: Drawn) -> (f32, f32) {
    let white = Color::from_rgb8(255, 255, 255);
    let bounds = LogicalRect { left: at, top: at, right: at + size.0, bottom: at + size.1 };
    let pixels = device
        .draw_pixels(SIDE, dpi, |context| match drawn {
            Drawn::Ink => context.draw_text_ink_centred(text, style, bounds, white),
            Drawn::Grown => context.draw_text_grown(text, style, (bounds, 1.4), white),
        })
        .expect("drawn");
    let coverage: Vec<f32> = pixels.bytes().chunks_exact(4).map(|pixel| f32::from(pixel[3]) / 255.0).collect();
    let middle = ink_middle(&coverage, SIDE as usize).expect("ink");
    let (scale, zoom) = (DpiScale::from_dots_per_inch(dpi), dpi as f32 / 96.0);
    // Letters that grow are placed as finely as their icon is.
    let shape = if matches!(drawn, Drawn::Ink) { scale.snap_rect(bounds) } else { bounds };
    (middle.x - (shape.left + shape.right) / 2.0 * zoom, middle.y - (shape.top + shape.bottom) / 2.0 * zoom)
}

#[test]
fn a_count_or_a_letter_in_a_shape_stands_in_its_middle_at_every_scale() {
    let device = RenderDevice::new().expect("a render device");
    let mut far = Vec::new();
    for (place, style, size, texts) in CASES {
        // Only a dock's tiles and Start's own grow.
        let ways = if size.0 >= 48.0 { &[Drawn::Ink, Drawn::Grown][..] } else { &[Drawn::Ink] };
        for drawn in ways.iter().copied() {
            for dpi in SCALES {
                for (text, at) in texts.iter().flat_map(|text| [20.0, 21.0, 22.0].map(|at| (*text, at))) {
                    let (x, y) = off_centre(&device, dpi, (style, size, at), text, drawn);
                    if x.abs() > NEAR || y.abs() > NEAR {
                        far.push(format!("{place}, {text} at {dpi}: {x:.2}, {y:.2}"));
                    }
                }
            }
        }
    }
    assert!(far.is_empty(), "{} off centre:\n{}", far.len(), far.join("\n"));
}
