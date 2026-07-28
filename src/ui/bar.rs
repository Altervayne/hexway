//! A single bar: owns its orientation and its three zones of widgets, and runs
//! the per-frame measure → place → draw pass through the render context.

// -- Crate Imports --
use super::layout::{Orientation, Zone, place_widgets};
use super::widget::Widget;
use super::widgets::Clock;
use crate::config::DockEdge;
use crate::render::{Error as RenderError, MeasureContext, RenderContext};

pub struct Bar {
    orientation: Orientation,
    start_widgets: Vec<Box<dyn Widget>>,
    center_widgets: Vec<Box<dyn Widget>>,
    end_widgets: Vec<Box<dyn Widget>>,
}

impl Bar {
    /// Build a bar for a dock edge, with the M1 widget set: a clock in the End
    /// zone (the conventional clock position).
    pub fn new(edge: DockEdge) -> Bar {
        let mut bar = Bar {
            orientation: Orientation::from(edge),
            start_widgets: Vec::new(),
            center_widgets: Vec::new(),
            end_widgets: Vec::new(),
        };
        bar.add_widget(Zone::End, Box::new(Clock::new()));
        bar
    }

    /// Append a widget to a zone, after any already there.
    pub fn add_widget(&mut self, zone: Zone, widget: Box<dyn Widget>) {
        match zone {
            Zone::Start => self.start_widgets.push(widget),
            Zone::Center => self.center_widgets.push(widget),
            Zone::End => self.end_widgets.push(widget),
        }
    }

    /// Draw the bar's widgets: measure and place them for the bar's current
    /// logical size, then draw each within its assigned bounds.
    pub fn draw(
        &self,
        context: &mut RenderContext<'_>,
        measure_context: &MeasureContext<'_>,
    ) -> Result<(), RenderError> {
        let placed = place_widgets(
            self.orientation,
            context.bar_size(),
            measure_context,
            &self.start_widgets,
            &self.center_widgets,
            &self.end_widgets,
        );
        for placement in placed {
            placement.widget.draw(context, placement.bounds)?;
        }
        Ok(())
    }
}
