//! Drawing the open card: its head row, then the rows of slots, faded out at
//! the head and the foot where they go on past it.

// -- Crate Imports --
use super::card::{BUTTON_ROUND, CardPart, SAYS, ShelfCard};
use super::card_ink::CardInk;
use super::rows::{LEAD, ROW};
use super::slots::SLOT_ROUND;
use crate::render::{Color, Error as RenderError, RenderContext, Stop, TextAlignment};

/// How much of an edge fades when rows run on past it: what shows of a row it
/// cuts, no more and no less than this. The last of it shows nothing.
const FADE: (f32, f32) = (LEAD, 40.0);
const FADE_GONE: f32 = 4.0;

impl ShelfCard {
    pub(super) fn draw(&self, context: &mut RenderContext<'_>, ink: &CardInk<'_>) -> Result<(), RenderError> {
        let (text, style, bounds) = &self.says;
        context.draw_text(text, *style, *bounds, ink.main, TextAlignment::Leading)?;
        for button in &self.buttons {
            ink.fill_plate(context, button.bounds, BUTTON_ROUND, self.hovered == Some(button.part))?;
            context.draw_text(&button.label, SAYS, button.bounds, ink.main, TextAlignment::Center)?;
            if self.focused == Some(button.part) {
                ink.ring(context, button.bounds, BUTTON_ROUND)?;
            }
        }
        if self.slots.is_empty() {
            return Ok(());
        }
        match self.fades() {
            Some(stops) => context.with_fade_down(self.run(), &stops, |context| self.draw_run(context, ink)),
            None => context.with_clip(self.run(), |context| self.draw_run(context, ink)),
        }
    }

    fn draw_run(&self, context: &mut RenderContext<'_>, ink: &CardInk<'_>) -> Result<(), RenderError> {
        for index in self.in_sight() {
            let here = [CardPart::Slot(index), CardPart::Remove(index)];
            let [on, held, at] = [self.hovered, self.pressed, self.focused].map(|part| part.is_some_and(|part| here.contains(&part)));
            let bounds = self.slot_bounds(index);
            self.slots[index].draw(context, bounds, ink, (on || at, held, self.hovered == Some(here[1])))?;
            if at {
                ink.ring(context, bounds, SLOT_ROUND)?;
            }
        }
        Ok(())
    }

    /// How strong the rows are down the card, when they go on past an edge.
    fn fades(&self) -> Option<[Stop; 6]> {
        let run = self.run();
        let high = run.bottom - run.top;
        let (above, below) = (self.scroll > 0.5, self.scroll + 0.5 < self.longest_scroll());
        // What shows of the row each edge cuts.
        let (head, foot) = ((-self.scroll).rem_euclid(ROW), (self.scroll + high).rem_euclid(ROW));
        let faded = |shows: f32| shows.clamp(FADE.0, FADE.1) / high;
        let shown = |runs_on: bool| Color::from_rgb8(0, 0, 0).with_alpha(if runs_on { 0.0 } else { 1.0 });
        let gone = FADE_GONE / high;
        (above || below).then(|| {
            [(0.0, shown(above)), (gone, shown(above)), (faded(head), shown(false)), (1.0 - faded(foot), shown(false)), (1.0 - gone, shown(below)), (1.0, shown(below))]
        })
    }
}
