//! The clock widget: measures itself to its time string and draws it within the
//! bounds the zone layout assigns. Invalidated once per second by a `WM_TIMER`
//! so the existing render path repaints it.

// -- Crate Imports --
use crate::platform::current_local_time;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, LogicalRect, LogicalSize, MeasureContext, RenderContext,
    TextAlignment, TextStyle,
};
use crate::ui::widget::{Widget, WidgetState};

/// Horizontal breathing room around the time string, in DIPs.
const CLOCK_HORIZONTAL_PADDING: f32 = 6.0;

pub struct Clock;

impl Clock {
    pub fn new() -> Clock {
        Clock
    }

    /// The current local time, formatted for display.
    fn current_text(&self) -> String {
        let time = current_local_time();
        format!("{:02}:{:02}:{:02}", time.hour, time.minute, time.second)
    }
}

impl Widget for Clock {
    fn measure(&self, context: &MeasureContext<'_>, available_thickness: f32) -> LogicalSize {
        let text_size = context.measure_text(&self.current_text(), TextStyle::BarPrimary);
        LogicalSize {
            width: text_size.width + CLOCK_HORIZONTAL_PADDING * 2.0,
            // Fill the bar's thickness so the text centers within it.
            height: available_thickness,
        }
    }

    fn draw(
        &self,
        context: &mut RenderContext<'_>,
        bounds: LogicalRect,
        _state: WidgetState,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        // The clock has no interactive appearance, so it ignores `state`.
        context.draw_text(
            &self.current_text(),
            TextStyle::BarPrimary,
            bounds,
            palette.text_primary,
            TextAlignment::Center,
        )
    }
}
