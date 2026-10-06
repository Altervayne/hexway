//! The hub-toggle button: the bar's Start-zone button. It renders like the clock,
//! highlights in the brand accent while the pointer hovers or presses it, and
//! reports "open the command hub" on click. The launchers live inside the hub, so
//! this button carries no target: it only opens the hub, which the application
//! anchors to this button.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, LogicalRect, LogicalSize, MeasureContext, RenderContext,
    TextAlignment, TextStyle,
};
use crate::ui::widget::{Widget, WidgetAction, WidgetState};

/// Horizontal breathing room around the label, in DIPs. Matches the clock so the
/// two labels sit with the same rhythm.
const TOGGLE_HORIZONTAL_PADDING: f32 = 6.0;

/// The button's fixed label: the Hexway wordmark, the conventional Start-zone
/// identity.
const TOGGLE_LABEL: &str = "Hexway";

/// The Start-zone button that opens the command hub. It has no per-instance state:
/// its label is fixed and its action is always "open the hub", so it is a
/// zero-field marker the bar places like any other widget.
pub struct HubToggleButton;

impl HubToggleButton {
    pub fn new() -> HubToggleButton {
        HubToggleButton
    }
}

impl Widget for HubToggleButton {
    fn measure(&self, context: &MeasureContext<'_>, available_thickness: f32) -> LogicalSize {
        let text_size = context.measure_text(TOGGLE_LABEL, TextStyle::BarPrimary);
        LogicalSize {
            width: text_size.width + TOGGLE_HORIZONTAL_PADDING * 2.0,
            // Fill the bar's thickness so the label centers within it.
            height: available_thickness,
        }
    }

    fn draw(
        &self,
        context: &mut RenderContext<'_>,
        bounds: LogicalRect,
        state: WidgetState,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        // Light up in the accent while the pointer engages the button.
        let color = if state.hovered || state.pressed {
            palette.accent
        } else {
            palette.text_primary
        };
        context.draw_text(
            TOGGLE_LABEL,
            TextStyle::BarPrimary,
            bounds,
            color,
            TextAlignment::Center,
        )
    }

    fn on_click(&self) -> WidgetAction {
        // The launchers live in the hub; the Start button only opens it. The
        // application looks up this button's drawn rect to anchor the popup.
        WidgetAction::OpenCommandHub
    }
}
