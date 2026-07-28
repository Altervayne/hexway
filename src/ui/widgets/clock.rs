//! The clock widget: measures itself to its time string and draws it within the
//! bounds the zone layout assigns. Invalidated once per second by a `WM_TIMER`
//! so the existing render path repaints it.

// -- Crate Imports --
use crate::platform::current_local_time;
use crate::render::{
    Color, Error as RenderError, LogicalRect, LogicalSize, MeasureContext, RenderContext,
    TextAlignment, TextStyle,
};
use crate::ui::widget::{Widget, WidgetState};

// ===================
//  Clock text color — warm off-white #E8E6E2. Readable on the dark bar; brand
//  orange stays reserved as an accent for later interactive widgets.
// ===================
const CLOCK_TEXT_COLOR: Color = Color {
    red: 0.909_803_9,
    green: 0.901_960_8,
    blue: 0.886_274_5,
    alpha: 1.0,
};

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
    ) -> Result<(), RenderError> {
        // The clock has no interactive appearance, so it ignores `state`.
        context.draw_text(
            &self.current_text(),
            TextStyle::BarPrimary,
            bounds,
            CLOCK_TEXT_COLOR,
            TextAlignment::Center,
        )
    }
}
