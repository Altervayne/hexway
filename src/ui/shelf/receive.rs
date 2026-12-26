//! The notch while files are dragged over it: it hangs one tile, the place
//! they land in, and shows no cells. It opens once the drag has rested, and
//! once the drag has left for a moment goes back to what it was: at rest, or
//! the card it was opened on.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::card::TOP;
use super::card_ink::CardInk;
use super::file_name::name_lines;
use super::notch::{LEAVES, RESTS, ShelfNotch, Stage};
use crate::locale::Catalog;
use crate::render::{Error as RenderError, LogicalRect, MeasureContext, RenderContext, TextAlignment, TextStyle};
use crate::ui::copy::SHELF_KEEP;
use crate::ui::glyphs::place_glyphs::DOWNLOADS;

/// The tile, and what the notch keeps free beside and under it.
const TILE: (f32, f32) = (100.0, 92.0);
const SIDES: f32 = 20.0;
const FOOT: f32 = 20.0;
const TILE_ROUND: f32 = 8.0;
const GLYPH: f32 = 20.0;
const GLYPH_GAP: f32 = 8.0;
const TEXT_SIDES: f32 = 10.0;
pub(super) const TEXT_ROOM: f32 = TILE.0 - 2.0 * TEXT_SIDES;
const LINE: f32 = 16.0;
pub(super) const WORDS: TextStyle = TextStyle::Caption;

/// The tile's words, on one line or two.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Tile {
    pub(super) lines: (String, Option<String>),
}

impl Tile {
    fn new(catalog: &Catalog, measure: &MeasureContext<'_>) -> Tile {
        let wide = |text: &str| measure.measure_text(text, WORDS).width;
        Tile { lines: name_lines(catalog.text(SHELF_KEEP), TEXT_ROOM, &wide) }
    }

    /// How wide the notch is with it, and how far down it hangs.
    pub(super) fn hangs() -> (f32, f32) {
        (TILE.0 + 2.0 * SIDES, TOP + TILE.1 + FOOT)
    }

    /// Draw it about `middle`.
    pub(super) fn draw(&self, context: &mut RenderContext<'_>, middle: f32, ink: &CardInk<'_>) -> Result<(), RenderError> {
        let bounds = LogicalRect { left: middle - TILE.0 / 2.0, top: TOP, right: middle + TILE.0 / 2.0, bottom: TOP + TILE.1 };
        let on = ink.fill_accent(context, bounds, TILE_ROUND)?;
        let (first, second) = &self.lines;
        let texts = [Some(first), second.as_ref()].into_iter().flatten();
        let high = GLYPH + GLYPH_GAP + LINE * texts.clone().count() as f32;
        let mut top = (bounds.top + bounds.bottom - high) / 2.0;
        let face = LogicalRect { left: middle - GLYPH / 2.0, top, right: middle + GLYPH / 2.0, bottom: top + GLYPH };
        context.stroke_glyph(&DOWNLOADS, face, on, ink.finish())?;
        top += GLYPH + GLYPH_GAP;
        for text in texts {
            let line = LogicalRect { left: bounds.left + TEXT_SIDES, top, right: bounds.right - TEXT_SIDES, bottom: top + LINE };
            context.draw_text(text, WORDS, line, on, TextAlignment::Center)?;
            top += LINE;
        }
        Ok(())
    }
}

impl ShelfNotch {
    /// Files are dragged over the notch at `now`, or `over` it no longer.
    /// Returns whether it has to be seen to again.
    pub fn drag(&mut self, over: bool, (catalog, measure): (&Catalog, &MeasureContext<'_>), now: Instant) -> bool {
        let before = self.turns;
        let to_receive = before.is_some_and(|(_, stage)| stage.receives());
        self.turns = match (over, self.stage.receives()) {
            (true, true) => None,
            (true, false) if to_receive => before,
            (true, false) => {
                (self.tile, self.pointed) = (Tile::new(catalog, measure), false);
                Some((now + RESTS, Stage::Receives { on_card: self.is_open() }))
            }
            (false, true) if before.is_none() => Some((now + LEAVES, self.under_the_drag())),
            (false, false) if to_receive => Some((now + LEAVES, self.under_the_drag())),
            (false, _) => before,
        };
        self.turns != before
    }

    /// The drag over the notch ended in a drop at `now`: the notch goes back
    /// at once to the card it was open on, or to rest.
    pub fn end_drag(&mut self, now: Instant) {
        if self.stage.receives() || self.turns.is_some_and(|(_, stage)| stage.receives()) {
            self.turns = Some((now, self.under_the_drag()));
            self.step(now);
        }
    }

    /// What the notch is without a drag over it.
    fn under_the_drag(&self) -> Stage {
        if self.is_open() { Stage::Open } else { Stage::Rest }
    }
}
