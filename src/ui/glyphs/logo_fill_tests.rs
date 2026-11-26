//! The logo drawn on a real device off screen: every way a glyph is drawn,
//! stroked or filled, in any ink or finish, fills the logo in its own two
//! colours, exactly as the bar and the brackets filled by hand, and never
//! strokes it or takes the ink's colour. The ink gives only its opacity.
//! Where a list names it, and in Hexway's own window slot, the logo is its
//! hinted row in the two colours, on no plate and never under 16 DIP. Hexway's
//! settings show the nut instead, stroked as any other glyph. The console
//! glow behind the logo keeps the brackets' colour, under a clip as well.

// -- Crate Imports --
use super::action_glyph;
use super::glyph_set::{HEXWAY_SETTINGS, SETTINGS};
use super::logo::{BAR, BRACKETS, BRAND_BAR, BRAND_BRACKETS, CANVAS, LOGO, draw_listed_glyph};
use super::logo_rows::{RowFit, logo_layout};
use super::own_logo::{draw_own_logo, paint_own_icon};
use super::start_logo::draw_start_logo_glow;
use crate::config::{StartTile, TileSize, TileTarget};
use crate::line_cap::rust_files_under;
use crate::render::theme::{AccentChoice, AccentPreset, Palette, ThemeChoice};
use crate::render::{
    Color, DpiScale, Error as RenderError, Glyph, GlyphFinish, LogicalPoint, LogicalRect, RenderContext, RenderDevice,
    Shadow, Shape,
};
use crate::ui::Page;
use crate::ui::start::{TileGlyph, tile_glyph};
use crate::ui::widget::QuickAction;

/// A way of drawing into a box.
type Paint = Box<dyn Fn(&mut RenderContext<'_>, LogicalRect) -> Result<(), RenderError>>;

/// A blue ink, far from the logo's oranges.
const INK: Color = Color::from_rgb8(0x20, 0xA0, 0xF0);

/// The pixels `paint` draws into a 48-pixel square at `dpi`, the box
/// `side` DIP square, centred.
fn drawn_at(device: &RenderDevice, dpi: u32, side: f32, paint: &Paint) -> Vec<u8> {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let middle = 24.0 * scale.device_pixel();
    let bounds = LogicalRect {
        left: middle - side / 2.0,
        top: middle - side / 2.0,
        right: middle + side / 2.0,
        bottom: middle + side / 2.0,
    };
    device.draw_pixels(48, dpi, |context| paint(context, bounds)).expect("drawn").bytes().to_vec()
}

/// The pixels `paint` draws into a 48-pixel square, the box inset 4 on
/// every side.
fn drawn(device: &RenderDevice, paint: &Paint) -> Vec<u8> {
    drawn_at(device, 96, 40.0, paint)
}

/// The bar and the brackets filled by hand in the logo's colours at `opacity`.
fn by_hand(opacity: f32) -> Paint {
    Box::new(move |context, bounds| {
        context.fill_glyph(&BAR, bounds, BRAND_BAR.with_alpha(opacity))?;
        context.fill_glyph(&BRACKETS, bounds, BRAND_BRACKETS.with_alpha(opacity))
    })
}

/// The hinted row for a box `side` DIP square, at least, filled by hand in
/// the logo's colours at `opacity`, centred where the box is.
fn hinted_by_hand(side: f32, opacity: f32) -> Paint {
    Box::new(move |context, bounds| {
        let center = LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 };
        let layout = logo_layout(center, side, context.dpi_scale(), RowFit::Nearest);
        context.fill_glyph(&layout.brackets, layout.bounds, BRAND_BRACKETS.with_alpha(opacity))?;
        context.fill_glyph(&layout.bar, layout.bounds, BRAND_BAR.with_alpha(opacity))
    })
}

/// Whether every pixel that shows (alpha 128 or more) of premultiplied BGRA
/// `pixels` is one of the logo's two colours, near enough for rounding.
pub(super) fn only_the_two_oranges(pixels: &[u8]) -> bool {
    let inks: [[u8; 3]; 2] = [[0xDD, 0x6B, 0x0D], [0xAC, 0x5C, 0x1A]];
    pixels.chunks(4).filter(|pixel| pixel[3] >= 128).all(|pixel| {
        let straight = [pixel[2], pixel[1], pixel[0]].map(|channel| u32::from(channel) * 255 / u32::from(pixel[3]));
        inks.iter().any(|ink| ink.iter().zip(straight).all(|(ink, channel)| u32::from(*ink).abs_diff(channel) <= 2))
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
fn settings_tile_glyph() -> &'static Glyph {
    match tile_glyph(&settings_tile()) {
        TileGlyph::Glyph(glyph) => glyph,
        other => panic!("the tile shows {other:?}"),
    }
}

#[test]
fn hexway_settings_show_the_nut_windows_settings_the_cog_and_hexway_the_logo() {
    assert_eq!(*action_glyph(QuickAction::OpenHexwaySettings), HEXWAY_SETTINGS);
    assert_eq!(*settings_tile_glyph(), HEXWAY_SETTINGS, "the Start tile for Hexway's settings");
    assert_eq!(*action_glyph(QuickAction::OpenSettings), SETTINGS, "Windows Settings keeps the cog");
    assert_eq!(*Page::GetStarted.glyph(), LOGO);
}

#[test]
fn hexway_s_own_window_slot_is_the_hinted_logo_on_no_plate() {
    let device = RenderDevice::new().expect("a render device");
    for (dpi, side) in [(96, 16.0), (96, 24.0), (120, 16.0), (144, 24.0), (168, 16.0), (168, 24.0)] {
        let slot: Paint = Box::new(|context, bounds| draw_own_logo(context, bounds, &Palette::CORRIDOR.logo, 1.0));
        let pixels = drawn_at(&device, dpi, side, &slot);
        assert!(pixels == drawn_at(&device, dpi, side, &hinted_by_hand(side, 1.0)), "the row at {side} DIP, {dpi}");
        assert!(only_the_two_oranges(&pixels), "no plate and no ink at {side} DIP, {dpi}");
        let faded: Paint = Box::new(|context, bounds| draw_own_logo(context, bounds, &Palette::CORRIDOR.logo, 0.5));
        assert!(drawn_at(&device, dpi, side, &faded) == drawn_at(&device, dpi, side, &hinted_by_hand(side, 0.5)));
    }
}

#[test]
fn a_derived_palette_draws_its_own_brackets_and_bar_in_every_logo_call() {
    let device = RenderDevice::new().expect("a render device");
    let palette = Palette::resolve(&ThemeChoice::with_accent(AccentChoice::Preset(AccentPreset::Verdant))).0;
    let inks = [palette.logo.brackets, palette.logo.bar].map(|colour| {
        [colour.red, colour.green, colour.blue].map(|channel| (channel * 255.0).round() as u8)
    });
    assert_ne!(palette.logo, Palette::CORRIDOR.logo);
    let (logo, derived) = (Page::GetStarted.glyph(), palette.logo);
    let paints: [Paint; 2] = [
        Box::new(move |context, bounds| draw_own_logo(context, bounds, &derived, 1.0)),
        Box::new(move |context, bounds| draw_listed_glyph(context, logo, bounds, INK, &derived, GlyphFinish::Round)),
    ];
    for paint in &paints {
        let pixels = drawn_at(&device, 96, 24.0, paint);
        let mut seen = [false; 2];
        for pixel in pixels.chunks(4).filter(|pixel| pixel[3] == 255) {
            let straight = [pixel[2], pixel[1], pixel[0]];
            let at = inks.iter().position(|ink| *ink == straight).expect("only the derived inks");
            seen[at] = true;
        }
        assert_eq!(seen, [true, true], "both derived inks draw");
    }
}

#[test]
fn the_drawn_window_icon_keeps_the_whole_logo_within_its_bitmap() {
    let device = RenderDevice::new().expect("a render device");
    // Windows' big icon at 175 and 250 percent, where the nearest rows, 60
    // and 84, would overhang; then sides a row fills exactly.
    for (side, dpi, row) in [(56, 168, 48), (80, 240, 72), (16, 96, 16), (32, 96, 32), (28, 168, 28)] {
        let scale = DpiScale::from_dots_per_inch(dpi);
        let middle = side as f32 / 2.0 * scale.device_pixel();
        let center = LogicalPoint { x: middle, y: middle };
        let box_side = side as f32 * scale.device_pixel();
        let layout = logo_layout(center, box_side, scale, RowFit::Within);
        assert_eq!(layout.pixels, row, "the largest row within {side} pixels at {dpi}");
        assert!(logo_layout(center, box_side, scale, RowFit::Nearest).pixels >= row);
        let drawn = device.draw_pixels(side, dpi, paint_own_icon).expect("drawn");
        let (bytes, side) = (drawn.bytes(), side as usize);
        let alpha = |column: usize, line: usize| bytes[(line * side + column) * 4 + 3];
        let margin = (side - row as usize) / 2;
        let middle = side / 2;
        let tips = (alpha(margin, middle), alpha(side - 1 - margin, middle));
        assert!(tips.0 >= 128 && tips.1 >= 128, "the bar's tips are drawn, {side} at {dpi}: {tips:?}");
        // The rasteriser may bleed a few levels one pixel past a vertex on a
        // pixel's edge, never further.
        let outside = |column: usize| column + 1 < margin || column > side - margin;
        let clear = (0..side).filter(|column| outside(*column)).all(|column| (0..side).all(|line| alpha(column, line) == 0));
        assert!(clear, "nothing past the row, so nothing cut at the bitmap's edges, {side} at {dpi}");
        assert!(only_the_two_oranges(bytes), "on no plate, {side} at {dpi}");
    }
}

#[test]
fn where_a_list_names_the_logo_it_is_the_hinted_row_never_under_16_dip() {
    let device = RenderDevice::new().expect("a render device");
    let named: [(&str, &'static Glyph); 1] = [("the Get started page", Page::GetStarted.glyph())];
    for (name, glyph) in named {
        for dpi in [96, 120, 144, 168] {
            // A Small tile's face leaves a 14 DIP box; the logo takes 16.
            for (side, drawn_side) in [(14.0, 16.0), (16.0, 16.0), (20.0, 20.0)] {
                let listed: Paint =
                    Box::new(move |context, bounds| {
                        draw_listed_glyph(context, glyph, bounds, INK, &Palette::CORRIDOR.logo, GlyphFinish::Round)
                    });
                let pixels = drawn_at(&device, dpi, side, &listed);
                let row = drawn_at(&device, dpi, side, &hinted_by_hand(drawn_side, 1.0));
                assert!(pixels == row, "{name}, {side} DIP at {dpi}");
                assert!(only_the_two_oranges(&pixels), "{name} takes none of the blue ink");
            }
        }
        let faded: Paint = Box::new(move |context, bounds| {
            draw_listed_glyph(context, glyph, bounds, INK.with_alpha(0.4), &Palette::CORRIDOR.logo, GlyphFinish::Square)
        });
        assert!(drawn(&device, &faded) == drawn(&device, &hinted_by_hand(40.0, 0.4)), "{name}: the ink's opacity");
    }
    for other in [&super::glyph_set::SEARCH, settings_tile_glyph()] {
        let listed: Paint =
            Box::new(move |context, bounds| {
                draw_listed_glyph(context, other, bounds, INK, &Palette::CORRIDOR.logo, GlyphFinish::Round)
            });
        let stroked: Paint = Box::new(move |context, bounds| context.stroke_glyph(other, bounds, INK, GlyphFinish::Round));
        assert!(drawn(&device, &listed) == drawn(&device, &stroked), "any other glyph, the nut too, is stroked");
    }
}

#[test]
fn the_console_glow_keeps_the_brackets_colour_and_draws_under_a_clip() {
    let device = RenderDevice::new().expect("a render device");
    let whole = LogicalRect { left: 0.0, top: 0.0, right: 48.0, bottom: 48.0 };
    let center = LogicalPoint { x: 24.0, y: 24.0 };
    let glow = device
        .draw_pixels(48, 96, |context| context.with_clip(whole, |context| draw_start_logo_glow(context, &[center], &Palette::CORRIDOR)))
        .expect("drawn");
    let strongest = glow.bytes().chunks(4).max_by_key(|pixel| pixel[3]).expect("pixels").to_vec();
    assert!(strongest[3] > 0, "the glow draws under a clip");
    let (blue, green, red) = (f32::from(strongest[0]), f32::from(strongest[1]), f32::from(strongest[2]));
    assert!(red > green && green > blue, "orange: {strongest:?}");
    assert!((green / red - 107.0 / 221.0).abs() < 0.05, "the brackets' #DD6B0D: {strongest:?}");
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
    let calls: [(&str, Paint); 5] = [
        ("stroked round", Box::new(|context, bounds| context.stroke_glyph(&LOGO, bounds, INK, GlyphFinish::Round))),
        ("stroked square", Box::new(|context, bounds| context.stroke_glyph(&LOGO, bounds, INK, GlyphFinish::Square))),
        (
            "stroked wide",
            Box::new(|context, bounds| context.stroke_glyph_at(&LOGO, bounds, INK, GlyphFinish::Round, 4.0)),
        ),
        ("filled in an ink", Box::new(|context, bounds| context.fill_glyph(&LOGO, bounds, INK))),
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
fn the_brand_pair_is_named_only_where_the_shipped_icon_is_drawn() {
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("ui");
    let mut files = Vec::new();
    rust_files_under(&ui, &mut files);
    let owners = ["logo.rs", "own_logo.rs"];
    let mut named_in = Vec::new();
    for path in files {
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
        if name.ends_with("_tests.rs") || owners.contains(&name.as_str()) {
            continue;
        }
        let contents = std::fs::read_to_string(&path).expect("source file is readable");
        if contents.contains("BRAND_") {
            named_in.push(name);
        }
    }
    assert!(named_in.is_empty(), "the brand pair is for the shipped icon only: {named_in:?}");
}

#[test]
fn a_faded_ink_fades_the_filled_logo() {
    let device = RenderDevice::new().expect("a render device");
    let faded: Paint = Box::new(|context, bounds| {
        context.stroke_glyph(&LOGO, bounds, INK.with_alpha(0.4), GlyphFinish::Round)
    });
    assert!(drawn(&device, &faded) == drawn(&device, &by_hand(0.4)));
}
