//! What the notch covers and draws where it has got to: its outline, the one
//! piece of glass under it and the bar, the part of its window that shows and
//! takes the pointer, and a frame of it.

// -- Crate Imports --
use super::card_ink::CardInk;
use super::cells::{CellMark, draw_cells};
use super::notch::{NotchFrame, OVERSHOOT, ShelfNotch, Stage};
use super::outline::hanging;
use super::skin::Skin;
use super::spring::Spring;
use crate::render::{DpiScale, Error as RenderError, GlassCorners, GlassPlate, Hanging, LogicalRect, RenderContext};

impl ShelfNotch {
    fn outline(&self, (width, height): (f32, f32), skin: &Skin<'_>) -> Hanging {
        let line = skin.line_at(self.band.height);
        hanging(width, height.max(line), (line, self.band.width / 2.0), self.console)
    }

    /// The farthest its size goes on its way, or the one it has.
    fn farthest(&self) -> (f32, f32) {
        let moving = self.width.moves() || self.height.moves();
        let farthest = |from: f32, spring: &Spring| match moving {
            true => from.max(spring.target) + (from - spring.target).abs() * OVERSHOOT,
            false => spring.value,
        };
        (farthest(self.from.0, &self.width), farthest(self.from.1, &self.height))
    }

    fn skin<'a>(&self, frame: &NotchFrame<'a>) -> Skin<'a> {
        Skin { palette: frame.palette, glass: frame.glass, console: self.console, tint: frame.tint }
    }

    /// The one piece of glass under the bar and the notch, drawn on `glass`.
    pub fn glass_plate(&self, frame: &NotchFrame<'_>) -> GlassPlate {
        let outline = self.outline((self.width.value, self.height.value), &self.skin(frame));
        let foot = self.farthest().1.max(self.band.height).ceil() + 1.0;
        let bounds = LogicalRect { left: 0.0, top: 0.0, right: self.band.width, bottom: foot };
        GlassPlate { hanging: Some(outline), ..GlassPlate::over(bounds, GlassCorners::SQUARE) }
    }

    /// Where its window shows and takes the pointer: the band, and under it
    /// each row of pixels as far as the outline goes. While it changes size,
    /// the larger of the two.
    pub fn reach(&self, scale: DpiScale, frame: &NotchFrame<'_>) -> Vec<LogicalRect> {
        let skin = self.skin(frame);
        let outline = self.outline(self.farthest(), &skin);
        let (pixel, half) = (scale.device_pixel(), (self.band.height - outline.line));
        let mut parts = vec![LogicalRect { left: 0.0, top: 0.0, right: self.band.width, bottom: self.band.height }];
        let mut row = scale.logical_to_physical(self.band.height);
        let foot = outline.left[7].y;
        while row as f32 * pixel < foot + half {
            let (top, bottom) = (row as f32 * pixel, (row + 1) as f32 * pixel);
            // The line lies half outside, so a row reaches as far as the
            // outline does one half of it higher.
            let across = outline.across((top - half).clamp(outline.line, foot)).unwrap_or_default();
            let (left, right) = ((((across.0 - half) / pixel).floor() * pixel), (((across.1 + half) / pixel).ceil() * pixel));
            match parts.last_mut().filter(|last| (last.left, last.right) == (left, right)) {
                Some(last) => last.bottom = bottom,
                None => parts.push(LogicalRect { left, top, right, bottom }),
            }
            row += 1;
        }
        parts
    }

    pub fn draw(&self, context: &mut RenderContext<'_>, frame: &NotchFrame<'_>) -> Result<(), RenderError> {
        let skin = self.skin(frame);
        let outline = self.outline((self.width.value, self.height.value), &skin);
        skin.draw(context, &outline)?;
        let mark = if self.files == 0 { CellMark::Nothing } else { CellMark::Count(self.files) };
        if !self.stage.receives() {
            draw_cells(context, (&[mark], (self.pointed || self.is_open()).then_some(0)), outline.middle, &skin.cells())?;
        }
        // Shown only as far down as the notch has come.
        let (middle, half) = (outline.middle, self.width.value / 2.0);
        let shown = LogicalRect { left: middle - half, top: 0.0, right: middle + half, bottom: self.height.value - 2.0 };
        if self.said > 0.0 {
            let width = self.size_of(Stage::Says).0;
            context.with_clip(shown, |context| self.words.draw(context, (middle, width), skin.words(), self.said))?;
        }
        if self.received > 0.0 {
            context.with_clip(shown, |context| self.tile.draw(context, middle, &CardInk::of(&skin, self.received)))?;
        }
        match &self.card {
            Some(card) if self.opened > 0.0 => context.with_clip(shown, |context| card.draw(context, &CardInk::of(&skin, self.opened))),
            _ => Ok(()),
        }
    }
}
