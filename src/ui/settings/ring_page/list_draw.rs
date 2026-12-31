//! The items as a line per slot: its grip, number, icon, name and kind, the
//! way into a second ring, and a cross. A free slot keeps its line, with a
//! plus that adds there and a cross that closes it.

// -- Crate Imports --
use super::RingPart;
use super::card_draw::centred;
use super::card_plan::{CROSS_WIDTH, CardPlan, GAP, NAME_LEFT, PADDING, TEXT_LINE, button_room};
use super::aim::RingOver;
use super::model::{RingKind, RingLine};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{SMALL_BUTTON_HEIGHT, draw_focus_ring};
use crate::ui::glyphs::glyph_edit::{CLOSE, PLUS};
use crate::ui::settings::layout::rect;
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsView, copy};

const ICON: f32 = 18.0;
const GRIP_SIDE: f32 = 12.0;
/// The grip's dots, by column and rise from the line's middle.
const GRIP: [(f32, f32); 6] = [(3.0, -4.0), (7.0, -4.0), (3.0, 0.0), (7.0, 0.0), (3.0, 4.0), (7.0, 4.0)];
const CROSS: f32 = 8.0;

impl SettingsView {
    /// The lines of `plan`, in the card at `card`.
    pub(super) fn draw_ring_lines(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        plan: &CardPlan,
        card: LogicalRect,
    ) -> Result<(), RenderError> {
        let lines = self.model.ring.shown().to_vec();
        for at in 0..self.model.ring.places() {
            let top = card.top + plan.line_top(at);
            let bounds = rect(card.left + plan.lines.left, top, card.left + plan.lines.right, top + plan.line);
            self.draw_ring_line(context, palette, (at, lines.get(at).and_then(Option::as_ref)), plan, (card, bounds))?;
        }
        if let Some(RingOver::Gap(gap)) = self.drag_over() {
            let y = card.top + plan.line_top(gap);
            let mark = rect(card.left + plan.lines.left + 8.0, y - 2.0, card.left + plan.lines.right - 8.0, y + 2.0);
            context.fill_rect(mark, palette.accent)?;
        }
        Ok(())
    }

    fn draw_ring_line(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (at, line): (usize, Option<&RingLine>),
        plan: &CardPlan,
        (card, bounds): (LogicalRect, LogicalRect),
    ) -> Result<(), RenderError> {
        self.ring_input.map.lines.push(bounds);
        let (name_middle, button_middle) = plan.line_middles(at);
        let (name_middle, button_middle) = (card.top + name_middle, card.top + button_middle);
        let marked = self.drag_over() == Some(RingOver::Slot(at));
        if marked || self.model.ring.view.chosen == Some(at) {
            let inside = rect(bounds.left + 1.0, bounds.top + 1.0, bounds.right - 1.0, bounds.bottom - 1.0);
            context.fill_rect(inside, palette.surface_control)?;
            context.fill_rect(LogicalRect { right: bounds.left + 3.0, ..inside }, palette.accent)?;
        }
        self.draw_ring_rule(context, palette, bounds, bounds.bottom)?;
        let finish = self.finish();
        let left = bounds.left + PADDING;
        for (column, rise) in GRIP {
            let (x, y) = (left + column, name_middle + rise);
            context.fill_rect(rect(x - 1.0, y - 1.0, x + 1.0, y + 1.0), palette.text_tertiary)?;
        }
        let number = centred(left + GRIP_SIDE + 8.0, left + GRIP_SIDE + 22.0, name_middle, TEXT_LINE);
        context.draw_text(&(at + 1).to_string(), TextStyle::Caption, number, palette.text_secondary, TextAlignment::Leading)?;
        let name_left = bounds.left + NAME_LEFT;
        let icon = centred(name_left - 12.0 - ICON, name_left - 12.0, name_middle, ICON);
        // A line's buttons are placed from its end, and drawn over the line's
        // own place so they answer first.
        let cross = centred(bounds.right - PADDING - CROSS_WIDTH, bounds.right - PADDING, button_middle, SMALL_BUTTON_HEIGHT);
        let part = if line.is_some() { RingPart::Remove(at) } else { RingPart::Shut(at) };
        let closes = line.is_some() || self.ring_is_free(at);
        let mut edge = cross.left - GAP;
        if closes {
            self.draw_ring_button(context, palette, cross, ("", part), false)?;
            let (x, y) = ((cross.left + cross.right) / 2.0, (cross.top + cross.bottom) / 2.0);
            let mark = rect(x - CROSS / 2.0, y - CROSS / 2.0, x + CROSS / 2.0, y + CROSS / 2.0);
            context.stroke_glyph(&CLOSE, mark, palette.text_primary, finish)?;
        }
        if line.is_some_and(|line| line.kind == RingKind::Second) {
            let label = self.catalog.text(copy::RING_EDIT_SECOND);
            let width = button_room(&|text, style| context.measure_text(text, style).width, label, true);
            let button = centred(edge - width, edge, button_middle, SMALL_BUTTON_HEIGHT);
            self.draw_ring_button(context, palette, button, (label, RingPart::Edit(at)), false)?;
            edge = button.left - GAP;
        }
        let name_right = if plan.wraps() { bounds.right - PADDING } else { edge - 6.0 };
        let words = centred(name_left, name_right, name_middle, 20.0);
        match line {
            Some(line) => {
                self.draw_line_icon(context, palette, &line.face, icon)?;
                self.draw_ring_names(context, palette, line, words)?;
            }
            None => {
                context.stroke_glyph(&PLUS, icon, palette.text_secondary, finish)?;
                let text = self.catalog.text(copy::RING_ADD_HERE);
                context.draw_text(text, TextStyle::Body, words, palette.text_secondary, TextAlignment::Leading)?;
            }
        }
        let target = Target::Ring(RingPart::Slot(at));
        self.hits.push((bounds, target));
        if self.shows_focus(target) {
            draw_focus_ring(context, palette, self.style, rect(bounds.left + 2.0, bounds.top + 2.0, bounds.right - 2.0, bounds.bottom - 2.0), 4.0)?;
        }
        Ok(())
    }
}
