//! A single bar: owns its orientation and its three zones of widgets, tracks the
//! pointer's hover/press state, and runs the per-frame measure -> place -> draw
//! pass through the render context. Drawing also records where each widget landed
//! so the next pointer event can hit-test against exactly what is on screen.

// -- Crate Imports --
use super::layout::{Orientation, WidgetPath, Zone, place_widgets};
use super::widget::{Widget, WidgetAction, WidgetState};
use super::widgets::{Clock, LauncherButton};
use crate::config::DockEdge;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, MeasureContext, RenderContext};

// #####################
// # Pointer event #
// #####################

/// A pointer interaction expressed in bar-local logical pixels. The application
/// converts the platform event's physical point to DIPs before building this, so
/// the bar reasons purely in the same logical space it draws in.
pub enum PointerEvent {
    Moved { position: LogicalPoint },
    Exited,
    Pressed { position: LogicalPoint },
    Released { position: LogicalPoint },
}

// #####################
// # Input outcome #
// #####################

/// What one pointer event asks of the application: whether the bar's appearance
/// changed (so it must repaint) and any action a completed click produced.
pub struct InputOutcome {
    pub needs_redraw: bool,
    pub action: WidgetAction,
}

// #####################
// # Interaction state #
// #####################

/// The bar's transient pointer state. `hovered` is the widget under the pointer;
/// `pressed` is the widget a left-press went down on, held until its release so a
/// click is only the two landing on the same widget.
#[derive(Clone, Copy, Default)]
struct InteractionState {
    hovered: Option<WidgetPath>,
    pressed: Option<WidgetPath>,
}

impl InteractionState {
    /// The draw-time state for the widget at `path`.
    fn state_for(&self, path: WidgetPath) -> WidgetState {
        WidgetState {
            hovered: self.hovered == Some(path),
            pressed: self.pressed == Some(path),
        }
    }
}

// #######
// # Bar #
// #######

pub struct Bar {
    orientation: Orientation,
    start_widgets: Vec<Box<dyn Widget>>,
    center_widgets: Vec<Box<dyn Widget>>,
    end_widgets: Vec<Box<dyn Widget>>,
    interaction: InteractionState,
    /// Where each widget was drawn last frame, in bar-local DIPs. Refreshed on
    /// every paint, so hit-testing always matches the on-screen pixels; empty
    /// before the first paint, where hit-tests simply miss.
    placement: Vec<(WidgetPath, LogicalRect)>,
}

impl Bar {
    /// Build a bar for a dock edge with the current widget set: a launcher in the
    /// Start zone (the conventional launcher position) and a clock in the End
    /// zone (the conventional clock position).
    pub fn new(edge: DockEdge) -> Bar {
        let mut bar = Bar {
            orientation: Orientation::from(edge),
            start_widgets: Vec::new(),
            center_widgets: Vec::new(),
            end_widgets: Vec::new(),
            interaction: InteractionState::default(),
            placement: Vec::new(),
        };
        bar.add_widget(Zone::Start, Box::new(LauncherButton::new()));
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
    /// logical size, record the placement for hit-testing, then draw each within
    /// its assigned bounds and interaction state.
    pub fn draw(
        &mut self,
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

        // Capture the geometry we are about to draw as the hit-test cache, so it
        // is never staler than the frame the user sees.
        let mut refreshed_placement = Vec::with_capacity(placed.len());
        for placement in &placed {
            refreshed_placement.push((placement.path, placement.bounds));
        }

        for placement in placed {
            let state = self.interaction.state_for(placement.path);
            placement.widget.draw(context, placement.bounds, state)?;
        }

        self.placement = refreshed_placement;
        Ok(())
    }

    /// Fold one pointer event into the interaction state, reporting whether the
    /// bar's appearance changed and any action a completed click produced. A
    /// repaint is requested only on a visual transition (hover or press changed),
    /// never for a move that stays within the same widget.
    pub fn on_mouse(&mut self, event: PointerEvent) -> InputOutcome {
        let previous_hovered = self.interaction.hovered;
        let previous_pressed = self.interaction.pressed;
        let mut action = WidgetAction::None;

        match event {
            PointerEvent::Moved { position } => {
                self.interaction.hovered = self.hit_test(position);
            }
            PointerEvent::Exited => {
                // A capture-drag keeps delivering moves, so a leave means the
                // pointer truly left the bar: drop the hover highlight. Any press
                // in flight is kept, since its release still arrives via capture.
                self.interaction.hovered = None;
            }
            PointerEvent::Pressed { position } => {
                let hit = self.hit_test(position);
                self.interaction.hovered = hit;
                self.interaction.pressed = hit;
            }
            PointerEvent::Released { position } => {
                let hit = self.hit_test(position);
                // A click is a press and a release landing on the same widget.
                if let Some(path) = hit {
                    if self.interaction.pressed == Some(path) {
                        if let Some(widget) = self.widget_at(path) {
                            action = widget.on_click();
                        }
                    }
                }
                self.interaction.hovered = hit;
                self.interaction.pressed = None;
            }
        }

        let needs_redraw = self.interaction.hovered != previous_hovered
            || self.interaction.pressed != previous_pressed;
        InputOutcome {
            needs_redraw,
            action,
        }
    }

    /// The widget under `position`, resolved against the last drawn placement.
    /// First match wins; the half-open `contains` keeps shared edges unambiguous.
    /// A point in padding, in an inter-widget gap, or outside every zone is a
    /// first-class miss.
    fn hit_test(&self, position: LogicalPoint) -> Option<WidgetPath> {
        self.placement
            .iter()
            .find(|(_, bounds)| bounds.contains(position))
            .map(|(path, _)| *path)
    }

    /// Borrow the widget a `WidgetPath` names, if it still exists.
    fn widget_at(&self, path: WidgetPath) -> Option<&dyn Widget> {
        let zone = match path.zone {
            Zone::Start => &self.start_widgets,
            Zone::Center => &self.center_widgets,
            Zone::End => &self.end_widgets,
        };
        zone.get(path.index).map(|widget| widget.as_ref())
    }
}
