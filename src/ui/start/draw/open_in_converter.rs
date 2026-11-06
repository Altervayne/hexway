//! The answer card's "Open in converter": a small action at the card's top
//! right, a label and the Ctrl+Enter keycap, on the echo line, which ends
//! before it. It washes under the pointer and is drawn only for an answer the
//! converter window has a page for. The footer names the same keys while such
//! a card is selected.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::shortcuts::key_by_id;
use crate::ui::controls::{draw_keycap, keycap_width};
use crate::ui::copy::{combo_parts, layout_legend};
use crate::ui::start::catalog::ResultLine;
use crate::ui::start::start_copy::OPEN_IN_CONVERTER;
use crate::ui::start::{Start, Target};

/// The action's height, and its distance from the card's top and right edges.
const HEIGHT: f32 = 20.0;
const INSET_TOP: f32 = 8.0;
pub(super) const INSET_RIGHT: f32 = 12.0;
/// The space left of the label, between label and keycap, and right of the keycap.
const PAD_LEFT: f32 = 6.0;
const GAP: f32 = 6.0;
const PAD_RIGHT: f32 = 4.0;
/// The gap kept between the echo and the action.
pub(super) const ECHO_GAP: f32 = 12.0;

/// The action's width around a label and a keycap of these widths.
pub(super) fn action_width(label_width: f32, keycap_width: f32) -> f32 {
    PAD_LEFT + label_width + GAP + keycap_width + PAD_RIGHT
}

impl Start {
    /// The text of the action's keycap, the keys of the shortcut tables'
    /// entry for it: "Ctrl+Enter".
    pub(in crate::ui::start) fn open_in_converter_chord(&self) -> String {
        let keys = key_by_id("start.open_converter").and_then(|entry| entry.keys.first());
        let parts = keys.map_or_else(Vec::new, |combo| combo_parts(combo, self.catalog, &layout_legend));
        parts.iter().map(|part| part.text.as_str()).collect::<Vec<_>>().join("+")
    }

    /// Whether the selected line is an answer card, which Enter copies.
    pub(super) fn selected_is_answer(&self) -> bool {
        matches!(self.selected.and_then(|index| self.lines.get(index)), Some(ResultLine::Answer(_)))
    }

    /// Whether the selected line is an answer the converter opens on.
    pub(super) fn selected_opens_converter(&self) -> bool {
        matches!(
            self.selected.and_then(|index| self.lines.get(index)),
            Some(ResultLine::Answer(answer)) if answer.open_with.is_some()
        )
    }

    /// Draw the action on the card at `card` for the answer at `index`, when
    /// the answer opens the converter, and give its bounds.
    pub(super) fn draw_open_in_converter(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        card: LogicalRect,
        index: usize,
    ) -> Result<Option<LogicalRect>, RenderError> {
        if !matches!(self.lines.get(index), Some(ResultLine::Answer(answer)) if answer.open_with.is_some()) {
            return Ok(None);
        }
        let (label, chord) = (self.text(OPEN_IN_CONVERTER), self.open_in_converter_chord());
        let label_width = context.measure_text(label, TextStyle::Label).width.ceil();
        let cap_width = keycap_width(context.measure_text(&chord, TextStyle::Label).width);
        let right = card.right - INSET_RIGHT;
        let top = card.top + INSET_TOP;
        let bounds = LogicalRect {
            left: right - action_width(label_width, cap_width),
            top,
            right,
            bottom: top + HEIGHT,
        };
        let hovered = self.hover == Some(Target::OpenInConverter(index));
        if hovered {
            match self.style {
                BarStyle::Premium => context.fill_shape(&Shape::RoundedRect { bounds, radius: 4.0 }, Fill::Solid(palette.accent_wash))?,
                BarStyle::Console => context.fill_rect(bounds, palette.accent_wash)?,
            }
        }
        let ink = if hovered { palette.text_primary } else { palette.text_tertiary };
        let text = LogicalRect {
            left: bounds.left + PAD_LEFT,
            right: bounds.left + PAD_LEFT + label_width,
            ..bounds
        };
        context.draw_text(label, TextStyle::Label, text, ink, TextAlignment::Leading)?;
        let middle = (bounds.top + bounds.bottom) / 2.0;
        draw_keycap(context, palette, self.style, &chord, bounds.right - PAD_RIGHT, middle, true)?;
        Ok(Some(bounds))
    }
}
