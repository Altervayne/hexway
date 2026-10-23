//! The logo drawn on a real device off screen: every way a glyph is drawn,
//! stroked or filled, in any ink or finish, fills the logo in its own two
//! colours, exactly as the bar and the brackets filled by hand, and never
//! strokes it or takes the ink's colour. The ink gives only its opacity.
//! Hexway's own Start tile and its own window's slot draw it the same way,
//! and the console glow behind it keeps the brackets' colour, under a clip
//! as well.

// -- Crate Imports --
use super::action_glyph;
use super::logo::{BAR, BAR_COLOUR, BRACKETS, BRACKETS_COLOUR, CANVAS, LOGO, draw_logo};
use super::own_logo::draw_own_logo;
use super::start_logo::draw_start_logo_glow;
use crate::config::{StartTile, TileSize, TileTarget};
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Glyph, GlyphFinish, LogicalPoint, LogicalRect, RenderContext, RenderDevice, Shadow,
    Shape,
};
use crate::ui::Page;
use crate::ui::start::{TileGlyph, tile_glyph};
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

/// The Start tile that opens Hexway's settings.
fn settings_tile() -> StartTile {
    StartTile {
        size: TileSize::Medium,
        label: "Hexway Settings".to_owned(),
        target: Some(TileTarget::Builtin("hexway_settings".to_owned())),
        locked: false,
        record: None,
        label_from_app: false,
        default_name: None,
        target_path: None,
        appearance: Default::default(),
    }
}

/// The glyph Hexway's settings tile shows.
fn tile_logo() -> &'static Glyph {
    match tile_glyph(&settings_tile()) {
        TileGlyph::Glyph(glyph) => glyph,
        other => panic!("the tile shows {other:?}"),
    }
}

#[test]
fn hexway_s_own_entries_hand_out_the_logo() {
    assert_eq!(*action_glyph(QuickAction::OpenHexwaySettings), LOGO);
    assert_eq!(*Page::GetStarted.glyph(), LOGO);
    assert_eq!(*tile_logo(), LOGO, "the Start tile for Hexway's settings");
}

#[test]
fn hexway_s_own_window_slot_fills_the_logo_in_its_own_colours() {
    let device = RenderDevice::new().expect("a render device");
    // With the plate at no opacity, only the logo inside it draws.
    let slot: Paint = Box::new(|context, bounds| draw_own_logo(context, bounds, 0.0, &Palette::CORRIDOR));
    let inset: Paint = Box::new(|context, bounds| {
        let inside = LogicalRect { left: bounds.left + 4.0, top: bounds.top + 4.0, right: bounds.right - 4.0, bottom: bounds.bottom - 4.0 };
        by_hand(1.0)(context, inside)
    });
    assert!(drawn(&device, &slot) == drawn(&device, &inset), "the own slot fills the logo as the reference does");
}

#[test]
fn the_console_glow_keeps_the_brackets_colour_and_draws_under_a_clip() {
    let device = RenderDevice::new().expect("a render device");
    let mut palette = Palette::CORRIDOR;
    palette.accent_glow = INK.with_alpha(palette.accent_glow.alpha);
    let whole = LogicalRect { left: 0.0, top: 0.0, right: 48.0, bottom: 48.0 };
    let center = LogicalPoint { x: 24.0, y: 24.0 };
    let glow = device
        .draw_pixels(48, 96, |context| context.with_clip(whole, |context| draw_start_logo_glow(context, &[center], &palette)))
        .expect("drawn");
    let strongest = glow.bytes().chunks(4).max_by_key(|pixel| pixel[3]).expect("pixels").to_vec();
    assert!(strongest[3] > 0, "the glow draws under a clip");
    assert!(strongest[2] > strongest[0], "orange, not the blue accent: {strongest:?}");
    let plain = device
        .draw_pixels(48, 96, |context| {
            context.with_clip(whole, |context| {
                let shadow = Shadow { offset: center, blur: 3.0, color: INK };
                context.draw_shadow(&[Shape::RoundedRect { bounds: whole, radius: 4.0 }], shadow)
            })
        })
        .expect("drawn");
    assert!(plain.bytes().chunks(4).all(|pixel| pixel[3] == 0), "a plain shadow still casts only at the top level");
}

#[test]
fn every_glyph_call_fills_the_logo_in_its_own_colours_and_never_strokes_it() {
    let device = RenderDevice::new().expect("a render device");
    let filled = drawn(&device, &by_hand(1.0));
    assert!(filled.chunks(4).any(|pixel| pixel[3] == 255), "the reference draws");
    let calls: [(&str, Paint); 8] = [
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
        (
            "the Start tile for Hexway's settings",
            Box::new(|context, bounds| context.stroke_glyph(tile_logo(), bounds, INK, GlyphFinish::Round)),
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
