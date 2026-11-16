//! The action row of Hexsnap's chip: text buttons, the first on the accent,
//! and the History button, an icon on the control plate that comes last and
//! whose tip says its name. The sizes here are the one source of the chip's
//! width (`chip_size`) and of where each button is drawn and hit.

// -- Crate Imports --
use super::capture_chip::{CaptureChip, ChipAction, width_of, width_of_context};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, GlyphFinish, LogicalRect, MeasureContext, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::centred_box;
use crate::ui::glyphs::history_glyphs::HISTORY;

/// An action's height and side padding, the gap between actions, and the
/// History icon's side.
pub(super) const ACTION: f32 = 20.0;
const ACTION_PADDING: f32 = 6.0;
const ACTION_GAP: f32 = 8.0;
const ICON: f32 = 14.0;

/// One button's width given its label's: the label, or the icon, between its
/// padding.
fn button_width(action: ChipAction, label: f32) -> f32 {
    let inside = if action == ChipAction::History { ICON } else { label };
    inside + ACTION_PADDING * 2.0
}

/// One action's width, measured.
pub(super) fn action_width(measure: &MeasureContext, (action, label): &(ChipAction, String)) -> f32 {
    button_width(*action, width_of(measure, label, TextStyle::Caption))
}

/// The actions' row width.
pub(super) fn actions_width(measure: &MeasureContext, actions: &[(ChipAction, String)]) -> f32 {
    let widths = actions.iter().map(|action| action_width(measure, action));
    widths.sum::<f32>() + ACTION_GAP * actions.len().saturating_sub(1) as f32
}

impl CaptureChip {
    /// Draw `actions` side by side from `left` at `top`, keeping each one's
    /// place for the pointer. With `primary`, the first button is the accent
    /// one, unless it is the History link.
    pub(super) fn draw_actions(
        &mut self,
        context: &mut RenderContext<'_>,
        look: (&Palette, BarStyle),
        actions: &[(ChipAction, String)],
        (left, top): (f32, f32),
        primary: bool,
    ) -> Result<(), RenderError> {
        let mut action_left = left;
        for (index, (action, label)) in actions.iter().enumerate() {
            let width = button_width(*action, width_of_context(context, label));
            let bounds = LogicalRect { left: action_left, top, right: action_left + width, bottom: top + ACTION };
            let accent = primary && index == 0 && *action != ChipAction::History;
            self.draw_button(context, look, (bounds, label), (*action, accent))?;
            action_left = bounds.right + ACTION_GAP;
        }
        Ok(())
    }

    /// A button: the primary text one on the accent, the others on the
    /// control plate, lit while the pointer is on it. The History button
    /// shows its icon in place of words.
    fn draw_button(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style): (&Palette, BarStyle),
        (bounds, label): (LogicalRect, &str),
        (action, primary): (ChipAction, bool),
    ) -> Result<(), RenderError> {
        let shape = match style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius: 4.0 },
            BarStyle::Console => Shape::Rect(bounds),
        };
        let lit = self.hover == Some(action);
        let (fill, ink) = match (primary, lit) {
            (true, _) => (palette.accent, palette.on_accent),
            (false, true) => (palette.surface_pressed, palette.text_primary),
            (false, false) => (palette.surface_control, palette.text_primary),
        };
        context.fill_shape(&shape, Fill::Solid(fill))?;
        if action == ChipAction::History {
            let finish = if style == BarStyle::Premium { GlyphFinish::Round } else { GlyphFinish::Square };
            context.stroke_glyph(&HISTORY, centred_box(bounds, ICON), ink, finish)?;
        } else {
            context.draw_text(label, TextStyle::Caption, bounds, ink, TextAlignment::Center)?;
        }
        self.hits.push((bounds, action));
        Ok(())
    }

    /// Where the History button is drawn, in the window's DIPs, while the
    /// pointer is on it.
    pub fn history_hovered(&self) -> Option<LogicalRect> {
        let on = self.hover.filter(|action| *action == ChipAction::History)?;
        self.hits.iter().find(|(_, action)| *action == on).map(|(bounds, _)| *bounds)
    }
}
