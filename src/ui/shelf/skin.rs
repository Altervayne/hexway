//! The ground of the bar and of what hangs from it, and the line along their
//! foot, each one stroke of the brush over one outline: nothing marks where
//! the bar ends and the notch begins. Over glass the bar's tint grows denser
//! under the line, to the opaque ground a card's words are read on.

// -- Crate Imports --
use super::cells::CellInks;
use super::outline::smooth;
use crate::render::theme::{GlassBar, Palette};
use crate::render::{Color, Error as RenderError, Hanging, LogicalPoint, LogicalRect, OwnedPath, RenderContext, ShapeAxis, Stop};

/// How far down the solid ground runs from its raised colour to its base.
const SHADED: f32 = 44.0;
/// The console's dots: one of a pixel every six.
const DOT_PITCH: f32 = 6.0;
const DOT: f32 = 1.0;
/// Where the light at the head of the glass is gone, how far under the line
/// the tint grows denser, and how dense it gets.
const HEAD_LIGHT: f32 = 28.0;
const POURS: f32 = 30.0;
const POURED: f32 = 0.97;
/// How many stops a smooth change is drawn with.
const SMOOTH_STEPS: usize = 8;
/// How far the light over the line reaches, in strokes one over the other, each
/// this much wider.
const GLOW_STROKES: usize = 7;
const GLOW_STEP: f32 = 3.4;
/// How far on each side of the middle the line stays bright, of what lies
/// under it, and where it has gone dim, of the whole width.
const BRIGHT_HALF: f32 = 90.0;
const BRIGHT: f32 = 0.7;
const DIM_AT: f32 = 0.18;

/// A cell's own ground under dark ink, and how much of its rim's colour is in
/// it under the pointer.
const LIGHT_CELL_STRENGTH: f32 = 0.72;
const LIGHT_CELL: Color = Color::from_rgb8(255, 251, 245).with_alpha(LIGHT_CELL_STRENGTH);
const LIT_CELL: f32 = 0.22;
const LIT_CELL_STRENGTH: f32 = 0.92;

/// What the ground and the line are drawn with.
pub(super) struct Skin<'a> {
    pub(super) palette: &'a Palette,
    pub(super) glass: Option<&'a GlassBar>,
    pub(super) console: bool,
    /// The bar's tint along it on glass, which a lens thins where nothing is
    /// written; empty on any other.
    pub(super) tint: &'a [Stop],
}

/// How the line runs from its ends to its middle.
struct Line {
    far: Color,
    /// How strong it is at the ends, and halfway in.
    low: f32,
    dim: f32,
    near: Color,
    width: f32,
    glow: f32,
}

fn is_light_ink(ink: Color) -> bool {
    ink.red + ink.green + ink.blue > 1.5
}

/// `colour` from `from` to `to` of its strength, smoothly.
fn smooth_stops(colour: Color, from: f32, to: f32) -> Vec<Stop> {
    let at = |step: usize| step as f32 / SMOOTH_STEPS as f32;
    (0..=SMOOTH_STEPS).map(|step| (at(step), colour.with_alpha(colour.alpha * (from + (to - from) * smooth(at(step)))))).collect()
}

/// `share` of the way from `one` to `other`, opaque.
fn mixed(one: Color, other: Color, share: f32) -> Color {
    let part = |from: f32, to: f32| from + (to - from) * share;
    Color { red: part(one.red, other.red), green: part(one.green, other.green), blue: part(one.blue, other.blue), alpha: 1.0 }
}

/// From `one` to `other`, both opaque, smoothly.
fn blended(one: Color, other: Color) -> Vec<Stop> {
    (0..=SMOOTH_STEPS).map(|step| step as f32 / SMOOTH_STEPS as f32).map(|share| (share, mixed(one, other, smooth(share)))).collect()
}

impl Skin<'_> {
    /// How far down the middle of the line runs, its foot on that of a band
    /// `band` high.
    pub(super) fn line_at(&self, band: f32) -> f32 {
        band - self.line().width / 2.0
    }

    fn line(&self) -> Line {
        let Some(glass) = self.glass else {
            return Line { far: self.palette.stroke_strong, low: 0.75, dim: 0.8, near: self.palette.accent, width: 1.0, glow: 0.0 };
        };
        let [ends, middle] = glass.finish.line;
        let dark = is_light_ink(glass.bar.text_primary);
        let far = ends.with_alpha(1.0);
        let width = glass.finish.line_width.max(1.0);
        match (glass.finish.beam.is_some(), glass.thin.is_some()) {
            (true, _) => Line { far, low: ends.alpha, dim: if dark { 0.6 } else { 0.8 }, near: middle, width, glow: if dark { 0.36 } else { 0.2 } },
            // A lens gives its line the ink, gone at the ends.
            (_, true) => Line { far, low: ends.alpha, dim: 0.5, near: middle, width, glow: 0.0 },
            _ => Line { far, low: ends.alpha, dim: 0.2, near: middle, width, glow: 0.0 },
        }
    }

    pub(super) fn draw(&self, context: &mut RenderContext<'_>, outline: &Hanging) -> Result<(), RenderError> {
        let (width, line) = (context.bar_size().width, outline.line);
        let ground = outline.ground_path(width);
        let foot = outline.left[7].y;
        match self.glass {
            None if self.console => {
                context.fill_path(&ground, self.palette.surface_base)?;
                self.draw_dots(context, outline, (width, foot))?;
            }
            None => context.fill_path_through(&ground, ShapeAxis::Vertical, (0.0, SHADED), &blended(self.palette.surface_raised, self.palette.surface_base))?,
            Some(glass) => {
                match self.tint {
                    [] => context.fill_path(&ground, glass.tint)?,
                    stops => context.fill_path_through(&ground, ShapeAxis::Horizontal, (0.0, width), stops)?,
                }
                context.fill_path_through(&ground, ShapeAxis::Vertical, (0.0, HEAD_LIGHT), &smooth_stops(glass.sheen, 1.0, 0.0))?;
                context.fill_path_through(&ground, ShapeAxis::Vertical, (line, line + POURS), &smooth_stops(glass.core, 0.0, POURED))?;
            }
        }
        self.draw_line(context, (outline, &ground), width)
    }

    /// The console's dots, down to the line and in each row under it as far as
    /// the outline goes.
    fn draw_dots(&self, context: &mut RenderContext<'_>, outline: &Hanging, (width, foot): (f32, f32)) -> Result<(), RenderError> {
        let grid = (LogicalPoint { x: outline.middle.rem_euclid(DOT_PITCH), y: DOT_PITCH / 2.0 }, DOT_PITCH, DOT);
        context.fill_dots(LogicalRect { left: 0.0, top: 0.0, right: width, bottom: outline.line - 1.0 }, grid, self.palette.texture_dot)?;
        let mut top = outline.line + 1.0;
        while top + DOT < foot - 1.0 {
            let across = [top, top + DOT].map(|down| outline.across(down));
            if let [Some(upper), Some(lower)] = across {
                let row = LogicalRect { left: upper.0.max(lower.0) + 2.0, top, right: upper.1.min(lower.1) - 2.0, bottom: top + DOT };
                context.fill_dots(row, grid, self.palette.texture_dot)?;
            }
            top += DOT;
        }
        Ok(())
    }

    /// The line, and its light on the `ground` it bounds: none falls outside,
    /// where the window may be cut to a size the outline has not come to.
    fn draw_line(&self, context: &mut RenderContext<'_>, (outline, ground): (&Hanging, &OwnedPath), width: f32) -> Result<(), RenderError> {
        let line = self.line();
        let path = outline.line_path(width);
        let half = BRIGHT_HALF / width.max(1.0);
        let stops = |strength: f32, outer: f32| -> Vec<Stop> {
            let far = |alpha: f32| line.far.with_alpha(line.far.alpha * alpha * strength * outer);
            let near = line.near.with_alpha(line.near.alpha * strength);
            let edge = (0.5 - BRIGHT * half).max(0.0);
            let dim = (0.5 - DIM_AT).max(0.05).min(edge);
            vec![(0.0, far(line.low)), (dim, far(line.dim)), (edge, near), (1.0 - edge, near), (1.0 - dim, far(line.dim)), (1.0, far(line.low))]
        };
        if line.glow > 0.0 {
            // Each stroke adds to the light of those inside it, and half of it
            // is on the ground.
            let strength = 1.0 - (1.0 - line.glow).powf(1.0 / (GLOW_STROKES as f32 / 2.0));
            context.with_path_clip(ground, |context| {
                (1..=GLOW_STROKES).try_for_each(|stroke| {
                    let share = strength * (1.0 - stroke as f32 / (GLOW_STROKES + 1) as f32);
                    context.stroke_path_through(&path, line.width + GLOW_STEP * stroke as f32, (0.0, width), &stops(share, 0.0))
                })
            })?;
        }
        context.stroke_path_through(&path, line.width, (0.0, width), &stops(1.0, 1.0))
    }

    /// What the cells on this ground are drawn in.
    pub(super) fn cells(&self) -> CellInks {
        let palette = self.glass.map_or(self.palette, |glass| &glass.bar);
        let rim = match self.glass {
            // Only the smoked glass takes the accent.
            Some(glass) if glass.finish.beam.is_none() => palette.text_primary,
            _ => palette.accent,
        };
        let lens = self.glass.is_some_and(|glass| glass.thin.is_some());
        let (ground, hovered) = if !lens && !is_light_ink(palette.text_primary) {
            (LIGHT_CELL, mixed(LIGHT_CELL, rim, LIT_CELL).with_alpha(LIT_CELL_STRENGTH))
        } else {
            (Color::TRANSPARENT, self.glass.map_or(palette.plate_hover, |glass| glass.open))
        };
        CellInks { rim, text: palette.text_primary, dash: palette.text_secondary, ground, hovered }
    }

    /// The ground of a card at its foot, opaque.
    pub(super) fn deep_ground(&self) -> Color {
        self.glass.map_or(self.palette.surface_base, |glass| glass.core).with_alpha(1.0)
    }

    pub(super) fn accent(&self) -> Color {
        self.glass.map_or(self.palette, |glass| &glass.bar).accent
    }

    /// The ink of what stands on the accent.
    pub(super) fn on_accent(&self) -> Color {
        self.glass.map_or(self.palette, |glass| &glass.bar).on_accent
    }

    /// The main and the quieter ink of words under the line.
    pub(super) fn words(&self) -> (Color, Color) {
        let palette = self.glass.map_or(self.palette, |glass| &glass.bar);
        (palette.text_primary, palette.text_secondary)
    }
}
