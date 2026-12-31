//! The strip about the chosen item: what it is, and what can be done with it.
//! While an item is dragged it says instead what letting go would do, and
//! takes a drop that removes. Its height follows the chosen item alone, so
//! nothing moves under a drag.

// -- Crate Imports --
use super::RingPart;
use super::card_plan::{GAP, PADDING, TEXT_LINE, button_room};
use super::model::{RingKind, RingLine, RingPageModel};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{SMALL_BUTTON_HEIGHT, wrap};
use crate::ui::settings::layout::rect;
use crate::ui::settings::{SettingsView, copy};

/// The strip's height with one row in it.
const ROW: f32 = 48.0;
const ICON: f32 = 18.0;

/// The strip's parts, each from the card's top left.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct StripPlan {
    pub(super) top: f32,
    pub(super) bottom: f32,
    /// The hint, wrapped, while no item is chosen.
    hint: Vec<String>,
    buttons: Vec<(String, RingPart, LogicalRect)>,
}

/// What the chosen item on slot `at` can do, in reading order.
fn actions(ring: &RingPageModel, at: usize, line: &RingLine, catalog: &Catalog) -> Vec<(String, RingPart)> {
    let text = |key| catalog.text(key).to_owned();
    let mut actions = Vec::new();
    let second = line.kind == RingKind::Second;
    if second {
        actions.push((text(copy::RING_EDIT_SECOND), RingPart::Open));
    }
    if line.face.why.is_some() {
        actions.push((text(copy::RING_AGAIN), RingPart::Again));
    }
    if ring.inside().is_some() {
        actions.push((text(copy::RING_OUT), RingPart::Out));
    } else if !second {
        let into = |slot: usize, held: &RingLine| (catalog.fill(copy::RING_INTO, [&held.face.name]), RingPart::Into(Some(slot)));
        let mut rings: Vec<(String, RingPart)> = ring.seconds().filter(|(slot, _)| *slot != at).map(|(slot, held)| into(slot, held)).collect();
        if rings.len() > 1 && !ring.view.moving {
            rings = vec![(text(copy::RING_INTO_ONE), RingPart::Into(None))];
        }
        actions.extend(rings);
    }
    actions.push((text(copy::RING_REMOVE), RingPart::Drop));
    actions
}

/// The strip from `top` in a card `width` wide: the item's name and its
/// buttons on one row, else the buttons in rows under it.
pub(super) fn plan_strip(
    ring: &RingPageModel,
    top: f32,
    width: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> StripPlan {
    let Some((at, line)) = ring.chosen() else {
        let room = (width - PADDING * 2.0).max(80.0);
        let hint = wrap(&|text| measure(text, TextStyle::Caption), catalog.text(copy::RING_HINT), room);
        let bottom = top + (hint.len() as f32 * TEXT_LINE + 20.0).max(ROW);
        return StripPlan { top, bottom, hint, buttons: Vec::new() };
    };
    let actions = actions(ring, at, line, catalog);
    let widths: Vec<f32> = actions.iter().map(|(label, _)| button_room(measure, label, true).min(width - PADDING * 2.0)).collect();
    let total: f32 = widths.iter().sum::<f32>() + GAP * widths.len().saturating_sub(1) as f32;
    let words = ICON + 8.0 + measure(&line.face.name, TextStyle::Body).ceil() + 12.0 + 80.0;
    let beside = PADDING * 2.0 + words + total <= width;
    let (mut left, mut row) = match beside {
        true => (width - PADDING - total, top + (ROW - SMALL_BUTTON_HEIGHT) / 2.0),
        false => (PADDING, top + 36.0),
    };
    let mut buttons = Vec::new();
    for ((label, part), wide) in actions.into_iter().zip(widths) {
        if left > PADDING && left + wide > width - PADDING + 0.5 {
            (left, row) = (PADDING, row + SMALL_BUTTON_HEIGHT + GAP);
        }
        buttons.push((label, part, rect(left, row, left + wide, row + SMALL_BUTTON_HEIGHT)));
        left += wide + GAP;
    }
    let bottom = if beside { top + ROW } else { row + SMALL_BUTTON_HEIGHT + 10.0 };
    StripPlan { top, bottom, hint: Vec::new(), buttons }
}

impl SettingsView {
    /// The strip of `plan` in the card at `card`.
    pub(super) fn draw_ring_strip(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        plan: &StripPlan,
        card: LogicalRect,
    ) -> Result<(), RenderError> {
        let bounds = rect(card.left, card.top + plan.top, card.right, card.top + plan.bottom);
        self.ring_input.map.strip = Some(bounds);
        self.draw_ring_rule(context, palette, card, bounds.top)?;
        self.draw_ring_rule(context, palette, card, bounds.bottom)?;
        if let Some((words, hot)) = self.drag_words() {
            if hot {
                context.fill_rect(bounds, palette.surface_control)?;
            }
            let lines = wrap(&|text| context.measure_text(text, TextStyle::Caption).width, &words, bounds.width() - PADDING * 2.0);
            let mut top = ((bounds.top + bounds.bottom - lines.len() as f32 * TEXT_LINE) / 2.0).round();
            for line in lines {
                let words = rect(bounds.left + PADDING, top, bounds.right - PADDING, top + TEXT_LINE);
                context.draw_text(&line, TextStyle::Caption, words, palette.text_primary, TextAlignment::Center)?;
                top += TEXT_LINE;
            }
            return Ok(());
        }
        let chosen = self.model.ring.chosen().map(|(_, line)| line.clone());
        let Some(line) = chosen else {
            let mut top = ((bounds.top + bounds.bottom - plan.hint.len() as f32 * TEXT_LINE) / 2.0).round();
            for hint in &plan.hint {
                let words = rect(bounds.left + PADDING, top, bounds.right - PADDING, top + TEXT_LINE);
                context.draw_text(hint, TextStyle::Caption, words, palette.text_secondary, TextAlignment::Leading)?;
                top += TEXT_LINE;
            }
            return Ok(());
        };
        let middle = bounds.top + if plan.buttons.first().is_some_and(|(_, _, button)| button.top >= plan.top + 30.0) { 18.0 } else { ROW / 2.0 };
        let left = bounds.left + PADDING;
        let icon = rect(left, middle - ICON / 2.0, left + ICON, middle + ICON / 2.0);
        self.draw_line_icon(context, palette, &line.face, icon)?;
        let first = plan.buttons.iter().filter(|(_, _, button)| card.top + button.top < middle && middle < card.top + button.bottom);
        let right = first.map(|(_, _, button)| card.left + button.left - 8.0).fold(bounds.right - PADDING, f32::min);
        let words = rect(icon.right + 8.0, middle - 10.0, right.max(icon.right + 8.0), middle + 10.0);
        self.draw_ring_names(context, palette, &line, words)?;
        for (label, part, button) in &plan.buttons {
            let button = rect(card.left + button.left, card.top + button.top, card.left + button.right, card.top + button.bottom);
            self.draw_ring_button(context, palette, button, (label, *part), false)?;
        }
        Ok(())
    }
}
