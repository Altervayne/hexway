//! The module logos against their shipped drawings and on a real device off
//! screen: every figure is the svg's points in the svg's fill, the brackets
//! are Hexway's hinted pixels, each logo keeps inside its box, the motif sits
//! on the brackets' centre at every row, and Hexpick's three tones stay apart
//! on a light ground.

// -- Crate Imports --
use super::logo::{BRACKETS, BRAND_BRACKETS};
use super::logo_rows::{RowFit, logo_layout, row_sides};
use super::module_logo_draw::draw_module_logo;
use super::module_logos::{ModuleLogo, TABS};
use crate::render::theme::{
    AccentChoice, AccentPreset, Ground, LogoInks, Palette, SurfaceChoice, SurfaceFamily, ThemeChoice,
};
use crate::render::{Color, DpiScale, Glyph, GlyphStep, LogicalPoint, LogicalRect, RenderDevice};

const LOGOS: [ModuleLogo; 4] = [ModuleLogo::Hexsnap, ModuleLogo::Hexpick, ModuleLogo::Hexspan, ModuleLogo::Hexboard];

/// A figure's points and its fill, eight-bit red, green and blue.
type Filled = (Vec<(f32, f32)>, [u8; 3]);

/// The shipped drawing of `logo`.
fn source(logo: ModuleLogo) -> &'static str {
    match logo {
        ModuleLogo::Hexsnap => include_str!("../../../assets/hexsnap.svg"),
        ModuleLogo::Hexpick => include_str!("../../../assets/hexpick.svg"),
        ModuleLogo::Hexspan => include_str!("../../../assets/hexspan.svg"),
        ModuleLogo::Hexboard => include_str!("../../../assets/hexboard.svg"),
    }
}

/// The text between `start` and the next quote.
fn attribute<'a>(text: &'a str, start: &str) -> &'a str {
    let at = text.find(start).expect("the attribute") + start.len();
    let rest = &text[at..];
    &rest[..rest.find('"').expect("a closing quote")]
}

/// Every polygon of an svg, in order, with its fill.
fn polygons(svg: &str) -> Vec<Filled> {
    svg.split("<polygon ")
        .skip(1)
        .map(|polygon| {
            let points = attribute(polygon, "points=\"")
                .split_whitespace()
                .map(|pair| {
                    let (x, y) = pair.split_once(',').expect("x,y");
                    (x.parse().expect("a number"), y.parse().expect("a number"))
                })
                .collect();
            let hex = attribute(polygon, "fill=\"#");
            let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).expect("hex");
            (points, [channel(0), channel(2), channel(4)])
        })
        .collect()
}

/// Each figure's points, in order.
fn figures(glyph: &Glyph) -> Vec<Vec<(f32, f32)>> {
    let mut figures: Vec<Vec<(f32, f32)>> = Vec::new();
    for step in glyph.steps {
        match *step {
            GlyphStep::Move(x, y) => figures.push(vec![(x, y)]),
            GlyphStep::Line(x, y) => figures.last_mut().expect("a figure is open").push((x, y)),
            GlyphStep::Close => {}
            GlyphStep::Arc { .. } => panic!("the logos have no arc"),
        }
    }
    figures
}

fn rgb(color: Color) -> [u8; 3] {
    [color.red, color.green, color.blue].map(|channel| (channel * 255.0).round() as u8)
}

/// What `logo` draws in `inks`, figure by figure.
fn drawn_figures(logo: ModuleLogo, inks: &LogoInks) -> Vec<Filled> {
    let mut glyphs = vec![(BRACKETS, inks.brackets), (TABS, inks.bar)];
    glyphs.extend(logo.motif().iter().map(|(glyph, ink)| (*glyph, ink.of(inks))));
    for (glyph, _) in &glyphs {
        let closes = glyph.steps.iter().filter(|step| **step == GlyphStep::Close).count();
        assert_eq!(closes, figures(glyph).len(), "every figure is closed");
        assert_eq!(glyph.canvas, 500.0);
        assert!(glyph.parts.is_empty(), "drawn in the ink a call names");
    }
    glyphs
        .into_iter()
        .flat_map(|(glyph, ink)| figures(&glyph).into_iter().map(move |figure| (figure, rgb(ink))))
        .collect()
}

/// The pixels `logo` draws in `inks` into a `canvas`-pixel square at `dpi`,
/// its box `side` DIP square and centred.
fn drawn(device: &RenderDevice, logo: ModuleLogo, inks: &LogoInks, canvas: u32, dpi: u32, side: f32) -> Vec<u8> {
    let middle = canvas as f32 / 2.0 * DpiScale::from_dots_per_inch(dpi).device_pixel();
    let bounds = LogicalRect {
        left: middle - side / 2.0,
        top: middle - side / 2.0,
        right: middle + side / 2.0,
        bottom: middle + side / 2.0,
    };
    let pixels = device.draw_pixels(canvas, dpi, |context| draw_module_logo(context, bounds, logo, inks, 1.0));
    pixels.expect("drawn").bytes().to_vec()
}

/// `inks` with the brackets' ink alone kept, or every ink but theirs.
fn only(inks: LogoInks, the_brackets: bool) -> LogoInks {
    let kept = |ink: Color, keep: bool| if keep { ink } else { Color::TRANSPARENT };
    let rest = !the_brackets;
    LogoInks {
        brackets: kept(inks.brackets, the_brackets),
        bar: kept(inks.bar, rest),
        motif: kept(inks.motif, rest),
        petal_near: kept(inks.petal_near, rest),
        petal_far: kept(inks.petal_far, rest),
    }
}

/// The alpha-weighted centre of premultiplied BGRA `pixels`, `side` across.
fn centre_of(pixels: &[u8], side: u32) -> (f32, f32) {
    let (mut weight, mut x, mut y) = (0.0, 0.0, 0.0);
    for (index, pixel) in pixels.chunks(4).enumerate() {
        let alpha = f32::from(pixel[3]);
        let (column, line) = ((index as u32 % side) as f32 + 0.5, (index as u32 / side) as f32 + 0.5);
        weight += alpha;
        x += alpha * column;
        y += alpha * line;
    }
    assert!(weight > 0.0, "something is drawn");
    (x / weight, y / weight)
}

#[test]
fn every_figure_is_the_shipped_drawing_s_points_in_its_fill() {
    for logo in LOGOS {
        let mut shipped = polygons(source(logo));
        let ours = drawn_figures(logo, &LogoInks::CORRIDOR);
        assert_eq!(ours.len(), shipped.len(), "{logo:?}: as many figures");
        for figure in ours {
            let found = shipped.iter().position(|polygon| *polygon == figure);
            let at = found.unwrap_or_else(|| panic!("{logo:?}: {figure:?} is in the svg"));
            shipped.remove(at);
        }
    }
}

#[test]
fn the_brackets_are_hexway_s_hinted_pixels() {
    let device = RenderDevice::new().expect("a render device");
    let brand = LogoInks { brackets: BRAND_BRACKETS, ..LogoInks::CORRIDOR };
    let brackets = only(brand, true);
    for dpi in [96, 120, 144, 168, 192] {
        for (side, drawn_side) in [(14.0, 16.0), (16.0, 16.0), (20.0, 20.0), (24.0, 24.0), (36.0, 36.0)] {
            let middle = 24.0 * DpiScale::from_dots_per_inch(dpi).device_pixel();
            let center = LogicalPoint { x: middle, y: middle };
            let by_hand = device
                .draw_pixels(48, dpi, |context| {
                    let layout = logo_layout(center, drawn_side, context.dpi_scale(), RowFit::Nearest);
                    context.fill_glyph(&layout.brackets, layout.bounds, BRAND_BRACKETS)
                })
                .expect("drawn");
            for logo in LOGOS {
                let pixels = drawn(&device, logo, &brackets, 48, dpi, side);
                assert!(pixels == by_hand.bytes(), "{logo:?}, {side} DIP at {dpi}");
            }
        }
    }
}

#[test]
fn each_logo_draws_inside_its_box_at_every_small_size() {
    let device = RenderDevice::new().expect("a render device");
    let canvas = 48_usize;
    for side in [16_usize, 20, 24, 30, 36] {
        let (start, end) = ((canvas - side) / 2, (canvas + side) / 2);
        let inside = |at: usize| (start..end).contains(&at);
        for logo in LOGOS {
            let pixels = drawn(&device, logo, &LogoInks::CORRIDOR, canvas as u32, 96, side as f32);
            let alpha = |column: usize, line: usize| pixels[(line * canvas + column) * 4 + 3];
            let outside = (0..canvas)
                .flat_map(|line| (0..canvas).map(move |column| (column, line)))
                .filter(|&(column, line)| !(inside(column) && inside(line)))
                .find(|&(column, line)| alpha(column, line) != 0);
            assert_eq!(outside, None, "{logo:?} at {side} pixels: no ink outside the box");
            let drawn_inside = (start..end).any(|line| (start..end).any(|column| alpha(column, line) == 255));
            assert!(drawn_inside, "{logo:?} at {side} pixels draws");
        }
    }
}

#[test]
fn the_motif_sits_on_the_brackets_centre_at_every_row() {
    let device = RenderDevice::new().expect("a render device");
    let brackets = only(LogoInks::CORRIDOR, true);
    let rest = only(LogoInks::CORRIDOR, false);
    let canvas = 96;
    let mut boxes: Vec<(u32, f32)> = row_sides().into_iter().map(|side| (96, side as f32)).collect();
    boxes.extend([120, 144, 168, 192].into_iter().flat_map(|dpi| [(dpi, 16.0), (dpi, 20.0), (dpi, 24.0)]));
    for (dpi, side) in boxes {
        for logo in LOGOS {
            let around = centre_of(&drawn(&device, logo, &brackets, canvas, dpi, side), canvas);
            let motif = centre_of(&drawn(&device, logo, &rest, canvas, dpi, side), canvas);
            let apart = (motif.0 - around.0).abs().max((motif.1 - around.1).abs());
            assert!(apart < 1.0, "{logo:?}, {side} DIP at {dpi}: {motif:?} against {around:?}");
        }
    }
}

#[test]
fn hexpick_s_three_tones_are_distinct_on_a_light_ground() {
    let device = RenderDevice::new().expect("a render device");
    let mut palettes = vec![Palette::CORRIDOR_LIGHT];
    for family in [SurfaceFamily::Parchment, SurfaceFamily::Fog, SurfaceFamily::Daylight] {
        for preset in AccentPreset::ALL {
            let choice = ThemeChoice {
                accent: AccentChoice::Preset(preset),
                ground: Ground::Light,
                surfaces: SurfaceChoice::Family(family),
                text: None,
            };
            palettes.push(Palette::resolve(&choice).0);
        }
    }
    // A pixel well inside the centre cell, a near petal and a far petal at
    // 24 pixels: the cells at (250, 250), (250, 148.725) and (250, 351.275).
    let cells = [(12_usize, 12_usize), (12, 7), (12, 16)];
    for palette in palettes {
        let inks = palette.logo;
        let tones = [inks.motif, inks.petal_near, inks.petal_far].map(rgb);
        let pixels = drawn(&device, ModuleLogo::Hexpick, &inks, 48, 96, 24.0);
        let drawn_tones = cells.map(|(column, line)| {
            let at = ((line + 12) * 48 + column + 12) * 4;
            assert_eq!(pixels[at + 3], 255, "the cell covers its pixel");
            [pixels[at + 2], pixels[at + 1], pixels[at]]
        });
        assert_eq!(drawn_tones, tones, "each cell in its ink");
        assert!(tones[0] != tones[1] && tones[1] != tones[2] && tones[0] != tones[2], "three tones: {tones:?}");
    }
}
