//! Drawing the open card: its head row, then the run of slots, cut at the
//! card's edges and faded out at one it goes on past.

// -- Crate Imports --
use super::card::{BUTTON_ROUND, CardPart, SAYS, ShelfCard};
use super::card_ink::CardInk;
use super::slots::SLOT_ROUND;
use crate::render::{Color, Error as RenderError, RenderContext, Stop, TextAlignment};

/// How much of an edge fades when slots run on past it, and how much of that
/// shows nothing.
const FADE: f32 = 56.0;
const FADE_GONE: f32 = 6.0;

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
            Some(stops) => context.with_fade_across(self.run(), &stops, |context| self.draw_run(context, ink)),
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

    /// How strong the run is across the card, when it goes on past an edge.
    fn fades(&self) -> Option<[Stop; 6]> {
        let (before, after) = (self.scroll > 0.5, self.scroll + 0.5 < self.longest_scroll());
        let run = self.run();
        let across = |length: f32| length / (run.right - run.left);
        let shown = |runs_on: bool| Color::from_rgb8(0, 0, 0).with_alpha(if runs_on { 0.0 } else { 1.0 });
        let (gone, whole) = (across(FADE_GONE), across(FADE));
        (before || after).then(|| {
            [(0.0, shown(before)), (gone, shown(before)), (whole, shown(false)), (1.0 - whole, shown(false)), (1.0 - gone, shown(after)), (1.0, shown(after))]
        })
    }
}
