//! A launcher button: a text-label widget that opens a target application. It
//! renders like the clock, highlights in the brand accent while the pointer
//! hovers or presses it, and reports a launch intent on click — the bar and the
//! application perform the launch, so this widget stays side-effect-free.

// -- Crate Imports --
use crate::render::{
    Color, Error as RenderError, LogicalRect, LogicalSize, MeasureContext, RenderContext,
    TextAlignment, TextStyle,
};
use crate::ui::widget::{Widget, WidgetAction, WidgetState};

// ===================
//  Resting label color — the warm off-white the clock uses, so the two bar
//  labels read as one family when the launcher is idle.
// ===================
const LAUNCHER_TEXT_COLOR: Color = Color {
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
const LAUNCHER_ACCENT_COLOR: Color = Color {
    red: 0.949_019_6,
    green: 0.549_019_6,
    blue: 0.156_862_75,
    alpha: 1.0,
};

/// Horizontal breathing room around the label, in DIPs. Matches the clock so the
/// two labels sit with the same rhythm.
const LAUNCHER_HORIZONTAL_PADDING: f32 = 6.0;

/// The application this button opens. A fixed stand-in for now; a per-user
/// configurable target arrives with the settings model.
const LAUNCHER_TARGET: &str = "explorer.exe";

/// The button's visible text. Placeholder copy, meant to be tuned later.
const LAUNCHER_LABEL: &str = "Files";

pub struct LauncherButton {
    label: &'static str,
    target: &'static str,
}

impl LauncherButton {
    pub fn new() -> LauncherButton {
        LauncherButton {
            label: LAUNCHER_LABEL,
            target: LAUNCHER_TARGET,
        }
    }
}

impl Widget for LauncherButton {
    fn measure(&self, context: &MeasureContext<'_>, available_thickness: f32) -> LogicalSize {
        let text_size = context.measure_text(self.label, TextStyle::BarPrimary);
        LogicalSize {
            width: text_size.width + LAUNCHER_HORIZONTAL_PADDING * 2.0,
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
            LAUNCHER_ACCENT_COLOR
        } else {
            LAUNCHER_TEXT_COLOR
        };
        context.draw_text(
            self.label,
            TextStyle::BarPrimary,
            bounds,
            color,
            TextAlignment::Center,
        )
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::LaunchApplication {
            target: self.target,
        }
    }
}
