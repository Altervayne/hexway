//! A single bar: owns its widgets and draws them through the render context. In
//! M0 it holds just the clock; the zone/layout model arrives in M1.

// -- Crate Imports --
use super::widgets::Clock;
use crate::render::{Error as RenderError, RenderContext};

pub struct Bar {
    clock: Clock,
}

impl Bar {
    pub fn new() -> Bar {
        Bar {
            clock: Clock::new(),
        }
    }

    /// Draw the bar's widgets into the frame's render context.
    pub fn draw(&self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        self.clock.draw(context)
    }
}
