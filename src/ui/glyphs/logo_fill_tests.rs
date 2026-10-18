//! The logo drawn on a real device off screen: every way a glyph is drawn,
//! stroked or filled, in any ink or finish, fills the logo in its own two
//! colours, exactly as the bar and the brackets filled by hand, and never
//! strokes it or takes the ink's colour. The ink gives only its opacity.

// -- Crate Imports --
use super::action_glyph;
use super::logo::{BAR, BAR_COLOUR, BRACKETS, BRACKETS_COLOUR, CANVAS, LOGO, draw_logo};
use crate::render::{Color, Error as RenderError, Glyph, GlyphFinish, LogicalRect, RenderContext, RenderDevice};
use crate::ui::Page;
use crate::ui::widget::QuickAction;

/// A way of drawing into a box.
type Paint = Box<dyn Fn(&mut RenderContext<'_>, LogicalRect) -> Result<(), RenderError>>;

/// A blue ink, far from the logo's oranges.
const INK: Color = Color::from_rgb8(0x20, 0xA0, 0xF0);

/// The pixels `paint` draws into a 48-pixel square, the box inset 4 on
/// every side.
fn drawn(device: &RenderDevice, paint: &Paint) -> Vec<u8> {
    let bounds = LogicalRect { left: 4.0, top: 4.0, right: 44.0, bottom: 44.0 };
    device.draw_pixels(48, 96, |context| paint(context, bounds)).expect("drawn").bytes().to_vec()
}

/// The bar and the brackets filled by hand in the logo's colours at `opacity`.
fn by_hand(opacity: f32) -> Paint {
    Box::new(move |context, bounds| {
        context.fill_glyph(&BAR, bounds, BAR_COLOUR.with_alpha(opacity))?;
        context.fill_glyph(&BRACKETS, bounds, BRACKETS_COLOUR.with_alpha(opacity))
    })
}

#[test]
fn hexway_s_own_entries_hand_out_the_logo() {
    assert_eq!(*action_glyph(QuickAction::OpenHexwaySettings), LOGO);
    assert_eq!(*Page::GetStarted.glyph(), LOGO);
}

#[test]
fn every_glyph_call_fills_the_logo_in_its_own_colours_and_never_strokes_it() {
    let device = RenderDevice::new().expect("a render device");
    let filled = drawn(&device, &by_hand(1.0));
    assert!(filled.chunks(4).any(|pixel| pixel[3] == 255), "the reference draws");
    let calls: [(&str, Paint); 7] = [
        ("stroked round", Box::new(|context, bounds| context.stroke_glyph(&LOGO, bounds, INK, GlyphFinish::Round))),
        ("stroked square", Box::new(|context, bounds| context.stroke_glyph(&LOGO, bounds, INK, GlyphFinish::Square))),
        (
            "stroked wide",
            Box::new(|context, bounds| context.stroke_glyph_at(&LOGO, bounds, INK, GlyphFinish::Round, 4.0)),
        ),
        ("filled in an ink", Box::new(|context, bounds| context.fill_glyph(&LOGO, bounds, INK))),
        ("the logo", Box::new(draw_logo)),
        (
            "the Settings action",
            Box::new(|context, bounds| {
                let glyph = action_glyph(QuickAction::OpenHexwaySettings);
                context.stroke_glyph(glyph, bounds, INK, GlyphFinish::Square)
            }),
        ),
        (
            "the Get started page",
            Box::new(|context, bounds| context.stroke_glyph(Page::GetStarted.glyph(), bounds, INK, GlyphFinish::Round)),
        ),
    ];
    for (name, paint) in &calls {
        let pixels = drawn(&device, paint);
        assert!(pixels == filled, "{name} fills the logo as the reference does");
        assert!(pixels.chunks(4).all(|pixel| pixel[0] <= pixel[2]), "{name} takes none of the blue ink");
    }

    let outline = Glyph { canvas: CANVAS, steps: LOGO.steps, parts: &[] };
    let stroked: Paint =
        Box::new(move |context, bounds| context.stroke_glyph(&outline, bounds, INK, GlyphFinish::Round));
    assert!(drawn(&device, &stroked) != filled, "an outline of the same figures draws otherwise");
}

#[test]
fn a_faded_ink_fades_the_filled_logo() {
    let device = RenderDevice::new().expect("a render device");
    let faded: Paint = Box::new(|context, bounds| {
        context.stroke_glyph(&LOGO, bounds, INK.with_alpha(0.4), GlyphFinish::Round)
    });
    assert!(drawn(&device, &faded) == drawn(&device, &by_hand(0.4)));
}
