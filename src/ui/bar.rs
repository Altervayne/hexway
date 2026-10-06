//! A single bar: owns its orientation and its three zones of widgets, tracks the
//! pointer's hover/press state, and runs the per-frame measure -> place -> draw
//! pass through the render context. Drawing also records where each widget landed
//! so the next pointer event can hit-test against exactly what is on screen.

// -- Std Imports --
use std::cell::Cell;
use std::rc::Rc;

// -- Crate Imports --
use super::layout::{Orientation, WidgetPath, Zone, place_widgets};
use super::widget::{Widget, WidgetAction, WidgetState};
use super::widgets::{Clock, HubToggleButton, MetricReadout, MetricSample, SharedMetric};
use crate::config::{BarForm, DockEdge};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, MeasureContext, RenderContext};

// #################
// # Pointer event #
// #################

/// A pointer interaction expressed in bar-local logical pixels. The application
/// converts the platform event's physical point to DIPs before building this, so
/// the bar reasons purely in the same logical space it draws in.
pub enum PointerEvent {
    Moved { position: LogicalPoint },
    Exited,
    Pressed { position: LogicalPoint },
    Released { position: LogicalPoint },
}

// #################
// # Input outcome #
// #################

/// What one pointer event asks of the application: whether the bar's appearance
/// changed (so it must repaint) and any action a completed click produced.
pub struct InputOutcome {
    pub needs_redraw: bool,
    pub action: WidgetAction,
    /// The bar-local rectangle of the widget the completed click landed on, when
    /// there was one. The application anchors the command hub to it (the Start
    /// button's rect), converting it to screen coordinates at open time. `None`
    /// for a click that produced no action.
    pub anchor: Option<LogicalRect>,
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
    /// Whether the bar is one strip or islands on a transparent band.
    form: BarForm,
    start_widgets: Vec<Box<dyn Widget>>,
    center_widgets: Vec<Box<dyn Widget>>,
    end_widgets: Vec<Box<dyn Widget>>,
    interaction: InteractionState,
    /// Where each widget was drawn last frame, in bar-local DIPs. Refreshed on
    /// every paint, so hit-testing always matches the on-screen pixels; empty
    /// before the first paint, where hit-tests simply miss.
    placement: Vec<(WidgetPath, LogicalRect)>,
    /// The writer ends of the three metric readouts' shared cells. The bar pushes
    /// each new sample here through the typed setters; each readout in `Center`
    /// holds a clone of its cell that it reads at draw time. One UI-thread-confined
    /// cell per metric, two handles apiece.
    metric_cells: MetricCells,
}

// ################
// # Metric cells #
// ################

/// The bar's writer ends of the three metric readouts' shared cells. Grouping
/// them keeps the bar's field list tidy and names each metric's cell at its use
/// site (`metric_cells.cpu`, `.memory`, `.network`).
struct MetricCells {
    cpu: SharedMetric,
    memory: SharedMetric,
    network: SharedMetric,
}

impl Bar {
    /// Build a bar for a dock edge with the current widget set: the hub-toggle
    /// button in the Start zone (the conventional Start position), the CPU, memory,
    /// and network readouts in the Center zone (in that reading order), and a clock
    /// in the End zone (the conventional clock position). The configured launchers
    /// live inside the hub, so the bar does not need the launcher config.
    pub fn new(edge: DockEdge, form: BarForm) -> Bar {
        // Create the three shared metric cells here: the bar keeps the writer end
        // of each in its fields and moves a clone of each into the matching
        // readout, so a later typed setter is visible to that widget's next draw.
        let metric_cells = MetricCells {
            cpu: Rc::new(Cell::new(None)),
            memory: Rc::new(Cell::new(None)),
            network: Rc::new(Cell::new(None)),
        };

        let cpu_readout = MetricReadout::new("CPU", Rc::clone(&metric_cells.cpu));
        let memory_readout = MetricReadout::new("RAM", Rc::clone(&metric_cells.memory));
        let network_readout = MetricReadout::new("NET", Rc::clone(&metric_cells.network));

        let mut bar = Bar {
            orientation: Orientation::from(edge),
            form,
            start_widgets: Vec::new(),
            center_widgets: Vec::new(),
            end_widgets: Vec::new(),
            interaction: InteractionState::default(),
            placement: Vec::new(),
            metric_cells,
        };
        bar.add_widget(Zone::Start, Box::new(HubToggleButton::new()));
        // Center order is CPU, then RAM, then NET.
        bar.add_widget(Zone::Center, Box::new(cpu_readout));
        bar.add_widget(Zone::Center, Box::new(memory_readout));
        bar.add_widget(Zone::Center, Box::new(network_readout));
        bar.add_widget(Zone::End, Box::new(Clock::new()));
        bar
    }

    /// Take a new edge and form after a settings change. The orientation follows
    /// the edge, and hover, press, and the hit-test cache are dropped: they
    /// belong to a layout that is gone. The metric cells are kept, so the
    /// readouts keep their last samples.
    pub fn apply(&mut self, edge: DockEdge, form: BarForm) {
        self.orientation = Orientation::from(edge);
        self.form = form;
        self.interaction = InteractionState::default();
        self.placement.clear();
    }

    /// Store the latest CPU-load sample for its readout to show on the next paint.
    /// Takes a raw `u8` and wraps it in the percent sample shape, so `app` hands
    /// over a plain scalar and never sees `ui`'s metric-sample type.
    pub fn set_cpu_load(&self, percent: u8) {
        self.metric_cells.cpu.set(Some(MetricSample::Percent(percent)));
    }

    /// Store the latest system memory-load sample for its readout to show on the
    /// next paint. Takes `&self`: the value lives behind the shared cell, so the
    /// writer needs no `&mut` to the bar; it and the readout's reader are the two
    /// ends of one UI-thread-confined `Rc<Cell>`.
    pub fn set_memory_load(&self, percent: u8) {
        self.metric_cells
            .memory
            .set(Some(MetricSample::Percent(percent)));
    }

    /// Store the latest network-throughput sample (bytes per second) for its
    /// readout to show on the next paint. Wraps the raw `u64` in the rate sample
    /// shape, keeping `ui`'s metric-sample type out of `app`.
    pub fn set_network_rate(&self, bytes_per_second: u64) {
        self.metric_cells
            .network
            .set(Some(MetricSample::Rate(bytes_per_second)));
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
    /// its assigned bounds and interaction state, in the colours of `palette`.
    /// Islands set each widget on a raised plate of its own; the band around
    /// them stays clear.
    pub fn draw(
        &mut self,
        context: &mut RenderContext<'_>,
        measure_context: &MeasureContext<'_>,
        palette: &Palette,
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
            if self.form == BarForm::Islands {
                context.fill_rect(placement.bounds, palette.surface_raised)?;
            }
            placement.widget.draw(context, placement.bounds, state, palette)?;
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
        let mut anchor = None;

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
                            // Carry the clicked widget's drawn rect up as the
                            // anchor, so the application can place the hub against
                            // the Start button without the widget ever holding a
                            // position (widgets stay pure `&self` drawers).
                            anchor = self.anchor_for(path);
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
            anchor,
        }
    }

    /// The bar-local rectangle a widget was last drawn at, looked up in the
    /// placement cache by its path, the same cache hit-testing resolves against,
    /// so the anchor matches the pixels the user clicked.
    fn anchor_for(&self, path: WidgetPath) -> Option<LogicalRect> {
        self.placement
            .iter()
            .find(|(candidate, _)| *candidate == path)
            .map(|(_, bounds)| *bounds)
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
