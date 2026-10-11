//! A single bar: its spec, its modules by zone, the pointer's hover and press,
//! and the per-frame layout -> draw pass. Each frame keeps its layout, so the
//! next pointer event hit-tests against exactly what is on screen: hit areas
//! partition the band, while Start anchors to what was drawn.

// Submodules.
mod axis_rect;
mod button_drag;
mod containers;
mod drag_layers;
mod drag_merge;
#[cfg(test)]
mod hive_gesture_tests;
mod drag_return;
mod hives;
mod hit_areas;
mod island_layers;
mod island_plan;
mod layout;
#[cfg(test)]
mod layout_metric_tests;
#[cfg(test)]
pub(super) mod layout_tests;
#[cfg(test)]
mod layout_vertical_tests;
mod list_layers;
mod member_underline;
mod metrics;
mod paint;
mod plan;
mod plates;
mod pointer;
mod pop_out_shape;
mod spec;
mod veil;
mod window_list;
mod window_list_bar;
#[cfg(test)]
mod window_list_own_tests;
#[cfg(test)]
mod window_list_pointer_tests;
#[cfg(test)]
mod window_list_tests;

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// -- Crate Imports --
use crate::config::BarModule;
use crate::locale::Catalog;
use crate::render::LogicalSize;
use crate::ui::glyphs::LoadingBoxes;
use crate::ui::widget::Widget;
use crate::ui::widgets::{
    Clock, ClockReading, StartButton, StartPicture, Telemetry, TelemetryCells, clock_lines,
};
use layout::{BarLayout, WidgetPath, Zone};
use pointer::InteractionState;

pub use metrics::band_thickness;
pub use drag_merge::{MergeDrop, MergeTarget};
pub use pointer::{PointerEvent, StartAnchor};
pub use spec::{BarLook, BarSpec, Density, ModuleKind, Orientation, WidgetFrame};
pub use veil::BarPainter;
pub use hives::{HiveFace, HiveSegment, hive_monograms};
pub use window_list::{MemberRow, SlotFace, WindowChild, WindowListView, WindowSlot};
pub use window_list_bar::WindowButtonHit;

/// The modules each zone holds, in order. A module with no widget yet is
/// skipped, so the middle of the bar stays empty, and so is one the bar's
/// content leaves out.
const ZONE_MODULES: [(Zone, &[ModuleKind]); 3] = [
    (
        Zone::Start,
        &[
            ModuleKind::StartButton,
            ModuleKind::Hives,
            ModuleKind::WindowList,
        ],
    ),
    (Zone::Center, &[ModuleKind::Media]),
    (
        Zone::End,
        &[
            ModuleKind::Telemetry,
            ModuleKind::Tray,
            ModuleKind::QuickSettings,
            ModuleKind::Clock,
            ModuleKind::Bell,
        ],
    ),
];

// #######
// # Bar #
// #######

pub struct Bar {
    spec: BarSpec,
    /// The language its words are in.
    catalog: &'static Catalog,
    /// Each zone's widgets, with the module each one draws.
    zones: [Vec<(ModuleKind, Box<dyn Widget>)>; 3],
    interaction: InteractionState,
    veil: veil::BarVeil,
    start_open: bool,
    /// Whether it floats over windows, popped out.
    floating: bool,
    /// Its islands as layers of their own, when they show one by one.
    island_layers: island_layers::IslandLayers,
    /// The last frame's layout and bar size; empty before the first paint,
    /// where hit-tests simply miss.
    layout: BarLayout,
    bar_size: LogicalSize,
    telemetry: TelemetryCells,
    clock: Rc<Cell<Option<ClockReading>>>,
    window_list: window_list::WindowListState,
    list_layers: list_layers::ListLayers,
    underline: member_underline::MemberUnderline,
    /// A press on a window button, and the reorder drag it became.
    drag: button_drag::ButtonDrag,
    /// Windows that want attention with no button on any bar: the count on
    /// the Start button's mark.
    start_attention: Rc<Cell<usize>>,
    /// The person's own picture on the Start button.
    start_picture: Rc<RefCell<Option<StartPicture>>>,
    /// The window buttons' icons on their way, and their spinners.
    loading: LoadingBoxes,
}

fn zone_index(zone: Zone) -> usize {
    match zone {
        Zone::Start => 0,
        Zone::Center => 1,
        Zone::End => 2,
    }
}

/// Each zone's widgets for what `spec` shows, drawing from the bar's shared
/// samples and the Start button's attention count and picture.
fn build_zones(
    spec: &BarSpec,
    telemetry: &TelemetryCells,
    clock: &Rc<Cell<Option<ClockReading>>>,
    start: (&Rc<Cell<usize>>, &Rc<RefCell<Option<StartPicture>>>),
) -> [Vec<(ModuleKind, Box<dyn Widget>)>; 3] {
    ZONE_MODULES.map(|(_, modules)| {
        modules
            .iter()
            .filter_map(|&kind| {
                let widget: Box<dyn Widget> = match kind {
                    ModuleKind::StartButton if spec.shows(BarModule::StartButton) => {
                        Box::new(StartButton::new(Rc::clone(start.0), Rc::clone(start.1)))
                    }
                    ModuleKind::Telemetry if spec.shows(BarModule::Telemetry) => {
                        Box::new(Telemetry::new(telemetry.clone()))
                    }
                    ModuleKind::Clock
                        if spec.shows(BarModule::Clock) || spec.shows(BarModule::Date) =>
                    {
                        Box::new(Clock::new(Rc::clone(clock)))
                    }
                    _ => return None,
                };
                Some((kind, widget))
            })
            .collect()
    })
}

impl Bar {
    pub fn new(spec: BarSpec, catalog: &'static Catalog) -> Bar {
        let telemetry = TelemetryCells::new();
        let clock = Rc::new(Cell::new(None));
        let start_attention = Rc::new(Cell::new(0));
        let start_picture = Rc::new(RefCell::new(None));
        let zones = build_zones(&spec, &telemetry, &clock, (&start_attention, &start_picture));
        Bar {
            spec,
            catalog,
            zones,
            interaction: InteractionState::default(),
            veil: veil::BarVeil::default(),
            start_open: false,
            floating: false,
            island_layers: island_layers::IslandLayers::default(),
            layout: BarLayout::default(),
            bar_size: LogicalSize {
                width: 0.0,
                height: 0.0,
            },
            telemetry,
            clock,
            window_list: window_list::WindowListState::default(),
            list_layers: list_layers::ListLayers::default(),
            underline: member_underline::MemberUnderline::default(),
            drag: button_drag::ButtonDrag::default(),
            start_attention,
            start_picture,
            loading: LoadingBoxes::default(),
        }
    }

    /// Take a new spec after a settings change. Hover, press, and the last
    /// layout belong to a look that is gone; the samples and Start's open
    /// state are kept.
    pub fn apply(&mut self, spec: BarSpec) {
        if spec.modules != self.spec.modules {
            let start = (&self.start_attention, &self.start_picture);
            self.zones = build_zones(&spec, &self.telemetry, &self.clock, start);
        }
        self.spec = spec;
        self.interaction = InteractionState::default();
        self.layout = BarLayout::default();
    }

    // ===================
    //  Samples and state. Each setter reports whether what the bar shows
    //  changed, so the caller repaints only then.
    // ===================

    pub fn set_cpu_load(&self, percent: u8) -> bool {
        self.telemetry.set_cpu(percent)
    }

    pub fn set_memory_load(&self, percent: u8) -> bool {
        self.telemetry.set_memory(percent)
    }

    /// The network rates show only on a horizontal console bar.
    pub fn set_network_rates(&self, received: u64, sent: u64) -> bool {
        let shown = self.spec.is_console() && self.spec.orientation() == Orientation::Horizontal;
        self.telemetry.set_network(received, sent, shown)
    }

    pub fn on_clock_tick(&self, reading: ClockReading) -> bool {
        let previous = self.clock.replace(Some(reading));
        clock_lines(previous, &self.spec, self.catalog)
            != clock_lines(Some(reading), &self.spec, self.catalog)
    }

    /// Draw in `catalog`'s language from the next frame.
    pub fn set_catalog(&mut self, catalog: &'static Catalog) {
        self.catalog = catalog;
    }

    /// How many windows want attention with no button on any bar.
    pub fn set_start_attention(&self, count: usize) -> bool {
        self.start_attention.replace(count) != count
    }

    /// What the Start button shows in place of the mark.
    pub fn set_start_picture(&self, picture: Option<StartPicture>) -> bool {
        let changed = *self.start_picture.borrow() != picture;
        self.start_picture.replace(picture);
        changed
    }

    /// Mark whether the bar floats over windows, popped out.
    pub fn set_floating(&mut self, floating: bool) -> bool {
        let changed = self.floating != floating;
        self.floating = floating;
        changed
    }

    /// Mark whether Start, opened from this bar's Start button, is on screen.
    pub fn set_start_open(&mut self, open: bool) -> bool {
        let changed = self.start_open != open;
        self.start_open = open;
        changed
    }

    fn widget_at(&self, path: WidgetPath) -> Option<&dyn Widget> {
        self.zones[zone_index(path.zone)]
            .get(path.index)
            .map(|(_, widget)| widget.as_ref())
    }
}
