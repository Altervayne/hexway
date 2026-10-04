//! The hub-toggle button: the bar's Start-zone button. It renders like the clock,
//! highlights in the brand accent while the pointer hovers or presses it, and
//! reports "open the command hub" on click. The applications it used to launch now
//! live inside the hub, so this button no longer carries a target — it only opens
//! the hub, which the application anchors to this button.

// -- Crate Imports --
use crate::render::{
    Color, Error as RenderError, LogicalRect, LogicalSize, MeasureContext, RenderContext,
    TextAlignment, TextStyle,
};
use crate::ui::widget::{Widget, WidgetAction, WidgetState};

// ===================
//  Resting label color — the warm off-white the clock uses, so the two bar
//  labels read as one family when the button is idle.
// ===================
const TOGGLE_TEXT_COLOR: Color = Color {
    red: 0.909_803_9,
    green: 0.901_960_8,
    blue: 0.886_274_5,
    alpha: 1.0,
};

// ===================
//  Accent color — Corridor brand orange (#F28C28), reserved for interactive
//  feedback. Shown while the pointer hovers or presses the button so the user
//  sees it is live.
// ===================
const TOGGLE_ACCENT_COLOR: Color = Color {
    red: 0.949_019_6,
    green: 0.549_019_6,
    blue: 0.156_862_75,
    alpha: 1.0,
};

/// Horizontal breathing room around the label, in DIPs. Matches the clock so the
/// two labels sit with the same rhythm.
const TOGGLE_HORIZONTAL_PADDING: f32 = 6.0;

/// The button's fixed label — the Hexway wordmark, the conventional Start-zone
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
    ) -> Result<(), RenderError> {
        // Light up in the accent while the pointer engages the button.
        let color = if state.hovered || state.pressed {
            TOGGLE_ACCENT_COLOR
        } else {
            TOGGLE_TEXT_COLOR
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
        // The launchers now live in the hub; the Start button only opens it. The
        // application looks up this button's drawn rect to anchor the popup.
        WidgetAction::OpenCommandHub
    }
}
