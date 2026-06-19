//! The clock widget: draws the current local time, invalidated once per second
//! by a `WM_TIMER` so the existing render path repaints it.

// -- Crate Imports --
use crate::platform::current_local_time;
use crate::render::{Color, Error as RenderError, RenderContext};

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

pub struct Clock;

impl Clock {
    pub fn new() -> Clock {
        Clock
    }

    /// Format the current local time and draw it through the render context.
    pub fn draw(&self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let time = current_local_time();
        let text = format!("{:02}:{:02}:{:02}", time.hour, time.minute, time.second);
        context.draw_text(&text, CLOCK_TEXT_COLOR)
    }
}
