//! What the open card is drawn in: the inks and plates of the ground it
//! stands on, at the strength it has come to.

// -- Crate Imports --
use super::skin::Skin;
use crate::render::{Color, Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape};

/// A plate under a button or the pointer, and one pressed or under the
/// pointer on a button, of the ink.
const VEIL: f32 = 0.08;
const OPEN_VEIL: f32 = 0.14;
const EDGE: f32 = 0.2;
const RING: f32 = 2.0;

pub(super) struct CardInk<'a> {
    skin: &'a Skin<'a>,
    /// How far the card has come into sight, to 1.
    pub(super) shown: f32,
    pub(super) main: Color,
    pub(super) quiet: Color,
}

impl<'a> CardInk<'a> {
    pub(super) fn of(skin: &'a Skin<'a>, shown: f32) -> CardInk<'a> {
        let (main, quiet) = skin.words();
        CardInk { skin, shown, main: main.with_alpha(main.alpha * shown), quiet: quiet.with_alpha(quiet.alpha * shown) }
    }

    /// The same inks at `share` of their strength.
    pub(super) fn fainter(&self, share: f32) -> CardInk<'a> {
        CardInk::of(self.skin, self.shown * share)
    }

    pub(super) fn finish(&self) -> GlyphFinish {
        if self.skin.console { GlyphFinish::Square } else { GlyphFinish::Round }
    }

    pub(super) fn shape(&self, bounds: LogicalRect, radius: f32) -> Shape {
        if self.skin.console { Shape::Rect(bounds) } else { Shape::RoundedRect { bounds, radius } }
    }

    pub(super) fn fill_plate(&self, context: &mut RenderContext<'_>, bounds: LogicalRect, radius: f32, deep: bool) -> Result<(), RenderError> {
        let veil = if deep { OPEN_VEIL } else { VEIL };
        context.fill_shape(&self.shape(bounds, radius), Fill::Solid(self.main.with_alpha(self.main.alpha * veil)))
    }

    /// Fill a tile with the accent. Returns the ink of what stands on it.
    pub(super) fn fill_accent(&self, context: &mut RenderContext<'_>, bounds: LogicalRect, radius: f32) -> Result<Color, RenderError> {
        let [accent, on] = [self.skin.accent(), self.skin.on_accent()].map(|colour| colour.with_alpha(colour.alpha * self.shown));
        context.fill_shape(&self.shape(bounds, radius), Fill::Solid(accent))?;
        Ok(on)
    }

    pub(super) fn fill_ground(&self, context: &mut RenderContext<'_>, bounds: LogicalRect, radius: f32) -> Result<(), RenderError> {
        context.fill_shape(&self.shape(bounds, radius), Fill::Solid(self.skin.deep_ground().with_alpha(self.shown)))
    }

    pub(super) fn outline(&self, context: &mut RenderContext<'_>, bounds: LogicalRect, radius: f32) -> Result<(), RenderError> {
        context.stroke_shape(&self.shape(bounds, radius), 1.0, self.main.with_alpha(self.main.alpha * EDGE))
    }

    /// Mark where the keyboard is, inside `bounds`.
    pub(super) fn ring(&self, context: &mut RenderContext<'_>, bounds: LogicalRect, radius: f32) -> Result<(), RenderError> {
        let accent = self.skin.accent();
        let within = RING / 2.0;
        let bounds = LogicalRect { left: bounds.left + within, top: bounds.top + within, right: bounds.right - within, bottom: bounds.bottom - within };
        context.stroke_shape(&self.shape(bounds, radius - within), RING, accent.with_alpha(accent.alpha * self.shown))
    }
}
