//! What each module does, as a picture in the theme's own colours: a colour
//! under a magnifier, a part of the screen being taken, a distance measured,
//! a list of what was copied.

// -- Crate Imports --
use crate::config::Module;
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError, LogicalPoint, LogicalRect, RenderContext};
use crate::ui::settings::pictures::Sketch;

/// The size the pictures are drawn at.
const WIDE: f32 = 320.0;
const HIGH: f32 = 112.0;
/// The dashes of the part being taken, and their gaps.
const DASH: (f32, f32) = (6.0, 4.0);

type Point = (f32, f32);

/// `module`'s picture in the middle of `view`, smaller where it is narrower.
pub(in crate::ui::settings) fn draw_module_picture(
    context: &mut RenderContext<'_>,
    view: LogicalRect,
    palette: &Palette,
    module: Module,
) -> Result<(), RenderError> {
    context.fill_rect(view, palette.surface_base)?;
    let scale = (view.width() / WIDE).min(view.height() / HIGH);
    let corner = LogicalPoint {
        x: view.left + (view.width() - WIDE * scale) / 2.0,
        y: view.top + (view.height() - HIGH * scale) / 2.0,
    };
    let sketch = &mut Sketch { context, corner, scale };
    match module {
        Module::Hexpick => pick(sketch, palette),
        Module::Hexsnap => snap(sketch, palette),
        Module::Hexspan => span(sketch, palette),
        Module::Hexboard => board(sketch, palette),
    }
}

/// An app's window, its corner at `(x, y)`.
fn window(sketch: &mut Sketch<'_, '_>, palette: &Palette, (x, y, width, height): (f32, f32, f32, f32)) -> Result<(), RenderError> {
    sketch.fill((x, y, width, height), 4.0, palette.surface_control)?;
    sketch.fill((x, y, width, 10.0), 4.0, palette.surface_pressed)?;
    sketch.fill((x + 8.0, y + 18.0, width * 0.55, 5.0), 2.0, palette.stroke_strong)?;
    sketch.fill((x + 8.0, y + 28.0, width * 0.7, 5.0), 2.0, palette.stroke_subtle)?;
    sketch.fill((x + 8.0, y + 38.0, width * 0.4, 5.0), 2.0, palette.stroke_subtle)
}

/// A hexagon on its side, `radius` from its middle to each corner.
fn hexagon(sketch: &mut Sketch<'_, '_>, (x, y): Point, radius: f32, ink: Color) -> Result<(), RenderError> {
    let (half, high) = (radius / 2.0, radius * 0.866);
    let corners = [(radius, 0.0), (half, high), (-half, high), (-radius, 0.0), (-half, -high), (half, -high)];
    sketch.polygon(&corners.map(|(across, down)| (x + across, y + down)), ink)
}

fn pick(sketch: &mut Sketch<'_, '_>, palette: &Palette) -> Result<(), RenderError> {
    window(sketch, palette, (40.0, 14.0, 150.0, 84.0))?;
    sketch.fill((96.0, 58.0, 40.0, 30.0), 3.0, palette.accent)?;
    sketch.fill((140.0, 58.0, 36.0, 30.0), 3.0, palette.text_tertiary)?;
    sketch.disc((150.0, 56.0), 30.0, palette.surface_raised)?;
    for cell in 0..25_u8 {
        let (column, line) = (cell % 5, cell / 5);
        let taken = column < 2 || (column == 2 && line >= 2);
        let ink = if taken { palette.accent } else { palette.surface_control };
        sketch.fill((132.5 + f32::from(column) * 7.0, 38.5 + f32::from(line) * 7.0, 6.0, 6.0), 0.0, ink)?;
    }
    sketch.edge((145.0, 51.0, 10.0, 10.0), (0.0, 2.0), palette.text_primary)?;
    sketch.edge((118.5, 24.5, 63.0, 63.0), (30.0, 3.0), palette.text_secondary)?;
    let handle = [(171.0, 77.0), (188.0, 94.0)];
    sketch.line(handle[0], handle[1], 6.0, palette.text_secondary)?;
    for end in handle {
        sketch.disc(end, 3.0, palette.text_secondary)?;
    }
    sketch.fill((202.0, 42.0, 82.0, 28.0), 6.0, palette.surface_pressed)?;
    hexagon(sketch, (218.0, 56.0), 8.0, palette.accent)?;
    sketch.fill((232.0, 53.0, 42.0, 6.0), 3.0, palette.text_primary)
}

fn snap(sketch: &mut Sketch<'_, '_>, palette: &Palette) -> Result<(), RenderError> {
    window(sketch, palette, (34.0, 10.0, 156.0, 90.0))?;
    window(sketch, palette, (150.0, 30.0, 136.0, 70.0))?;
    sketch.fill((96.0, 32.0, 132.0, 58.0), 0.0, palette.accent.with_alpha(0.16))?;
    let corners = [(96.0, 32.0), (228.0, 32.0), (228.0, 90.0), (96.0, 90.0)];
    for (index, &from) in corners.iter().enumerate() {
        dashed(sketch, from, corners[(index + 1) % corners.len()], palette.accent)?;
    }
    for (x, y) in corners {
        sketch.fill((x - 4.0, y - 4.0, 8.0, 8.0), 1.0, palette.accent)?;
    }
    sketch.line((228.0, 78.0), (228.0, 102.0), 2.0, palette.text_primary)?;
    sketch.line((216.0, 90.0), (240.0, 90.0), 2.0, palette.text_primary)?;
    sketch.fill((128.0, 96.0, 68.0, 14.0), 7.0, palette.surface_pressed)?;
    sketch.disc((140.0, 103.0), 4.0, palette.accent)?;
    sketch.fill((150.0, 101.0, 36.0, 4.0), 2.0, palette.text_secondary)
}

/// A dashed line along one side of the part being taken.
fn dashed(sketch: &mut Sketch<'_, '_>, from: Point, to: Point, ink: Color) -> Result<(), RenderError> {
    let length = (to.0 - from.0).hypot(to.1 - from.1);
    let at = |along: f32| {
        let part = (along / length).min(1.0);
        (from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part)
    };
    let mut along = 0.0;
    while along < length {
        sketch.line(at(along), at(along + DASH.0), 2.0, ink)?;
        along += DASH.0 + DASH.1;
    }
    Ok(())
}

fn span(sketch: &mut Sketch<'_, '_>, palette: &Palette) -> Result<(), RenderError> {
    window(sketch, palette, (30.0, 12.0, 110.0, 62.0))?;
    window(sketch, palette, (204.0, 12.0, 86.0, 62.0))?;
    sketch.line((140.0, 44.0), (204.0, 44.0), 2.0, palette.accent)?;
    for end in [140.0, 204.0] {
        sketch.line((end, 36.0), (end, 52.0), 2.0, palette.accent)?;
    }
    sketch.fill((150.0, 20.0, 44.0, 18.0), 4.0, palette.surface_pressed)?;
    sketch.fill((158.0, 27.0, 28.0, 4.0), 2.0, palette.text_primary)?;
    sketch.fill((30.0, 84.0, 260.0, 20.0), 3.0, palette.surface_pressed)?;
    for mark in 0..=32_u8 {
        let height = if mark % 4 == 0 { 11.0 } else { 6.0 };
        sketch.fill((33.5 + f32::from(mark) * 8.0, 84.0, 1.0, height), 0.0, palette.text_secondary)?;
    }
    Ok(())
}

fn board(sketch: &mut Sketch<'_, '_>, palette: &Palette) -> Result<(), RenderError> {
    let entry = |sketch: &mut Sketch<'_, '_>, (x, y): Point, fill: Color| {
        sketch.fill((x, y, 164.0, 28.0), 5.0, fill)?;
        sketch.fill((x + 142.0, y + 10.0, 8.0, 8.0), 1.0, palette.stroke_strong)
    };
    entry(sketch, (78.0, 8.0), palette.surface_control)?;
    sketch.fill((88.0, 16.0, 96.0, 4.0), 2.0, palette.text_secondary)?;
    sketch.fill((88.0, 25.0, 64.0, 4.0), 2.0, palette.stroke_strong)?;
    entry(sketch, (70.0, 40.0), palette.surface_pressed)?;
    sketch.fill((70.0, 46.0, 3.0, 16.0), 0.0, palette.accent)?;
    sketch.fill((80.0, 45.0, 30.0, 18.0), 2.0, palette.stroke_strong)?;
    sketch.polygon(&[(82.0, 61.0), (90.0, 51.0), (96.0, 58.0), (100.0, 54.0), (108.0, 61.0)], palette.accent)?;
    sketch.fill((120.0, 52.0, 70.0, 4.0), 2.0, palette.text_primary)?;
    entry(sketch, (78.0, 72.0), palette.surface_control)?;
    hexagon(sketch, (98.0, 86.0), 9.0, palette.accent)?;
    sketch.fill((114.0, 84.0, 58.0, 4.0), 2.0, palette.text_secondary)
}
