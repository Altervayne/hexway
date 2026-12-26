//! A style closer still: one corner of a surface, a button on it and a line
//! of words, the bar's corner or Start's with a few lines more.

// -- Crate Imports --
use super::parts::Style;
use super::sketch::Sketch;
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError};

const WHITE: Color = Color::from_rgb8(0xFF, 0xFF, 0xFF);

/// What the corner is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::settings) enum Piece {
    Bar,
    Start,
}

impl Sketch<'_, '_> {
    pub(super) fn piece(&mut self, palette: &Palette, (style, piece): (Style, Piece), (width, height): (f32, f32)) -> Result<(), RenderError> {
        // Drawn for a picture 84 by 52, and grown with a larger one.
        let k = (width / 84.0).min(height / 52.0).min(1.8);
        let square = style == Style::Console;
        let round = |radius: f32| if square { 0.0 } else { radius * k };
        let x = 9.0 * k;
        let y = if piece == Piece::Bar { height - 36.0 * k } else { 9.0 * k };
        let surface = (x, y, width - x + 20.0, height - y + 20.0);
        match style {
            Style::Console => {
                self.fill(surface, 0.0, palette.surface_base)?;
                self.edge(surface, (0.0, 1.5 * k), palette.stroke_strong)?;
                self.fill((x + 4.0 * k, y + 4.0 * k, surface.2, k), 0.0, palette.stroke_strong)?;
                self.fill((x - 1.0, y - 1.0, 16.0 * k, 3.0 * k), 0.0, palette.accent)?;
                self.fill((x - 1.0, y - 1.0, 3.0 * k, 14.0 * k), 0.0, palette.accent)?;
            }
            Style::Glass => {
                self.fill(surface, 15.0 * k, palette.surface_raised.with_alpha(0.36))?;
                self.edge(surface, (15.0 * k, 1.5), WHITE.with_alpha(0.85))?;
                self.fill((x + 14.0 * k, y + 2.0, surface.2, 1.5), 0.0, WHITE.with_alpha(0.75))?;
            }
            Style::Premium => {
                self.fill(surface, 15.0 * k, palette.surface_raised)?;
                self.frame(surface, 15.0 * k, palette.stroke_subtle)?;
            }
        }
        let (left, top, wide, high) = (x + 9.0 * k, y + 11.0 * k, 22.0 * k, 15.0 * k);
        let words = (left + wide + 7.0 * k, top + high / 2.0 - 2.5 * k);
        if square {
            self.edge((left, top, wide, high), (0.0, 1.5 * k), palette.accent)?;
            for at in [4.0, 10.0] {
                self.fill((left + at * k, top + 4.0 * k, 4.0 * k, high - 8.0 * k), 0.0, palette.accent)?;
            }
            let mut at = words.0;
            while at < width - 3.0 {
                self.fill((at, words.1, 7.0 * k, 5.0 * k), 0.0, palette.text_primary)?;
                at += 9.0 * k;
            }
        } else {
            self.fill((left, top, wide, high), high / 2.0, palette.accent)?;
            self.fill((words.0, words.1, (width - words.0 - 8.0 * k).max(8.0), 5.0 * k), 2.5 * k, palette.text_primary)?;
        }
        if piece == Piece::Bar {
            return Ok(());
        }
        let ink = palette.text_secondary;
        let mut line = 0;
        loop {
            let from = top + high + line as f32 * 13.0 * k;
            if from + 8.0 * k >= height - 4.0 {
                return Ok(());
            }
            let (at, share) = (from + 7.0 * k, if line % 2 == 0 { 0.85 } else { 0.6 });
            self.fill((left, at, 8.0 * k, 8.0 * k), round(4.0), ink)?;
            self.fill((left + 13.0 * k, at + 2.5 * k, (width - left - 24.0 * k) * share, 3.5 * k), round(1.75), ink)?;
            line += 1;
        }
    }
}
