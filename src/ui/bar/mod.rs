//! A single bar: its spec, its modules by zone, the pointer's hover and press,
//! and the per-frame layout -> draw pass. Each frame keeps its layout, so the
//! next pointer event hit-tests against exactly what is on screen: hit areas
//! partition the band, while Start anchors to what was drawn.

// Submodules.
mod app_entries;
mod app_name;
#[cfg(test)]
mod app_name_picture_tests;
#[cfg(test)]
mod app_name_tests;
mod arrange;
mod axis_rect;
mod badge_state;
#[cfg(test)]
mod badge_state_tests;
mod button_drag;
mod call_breaths;
mod center_zone;
mod centred_group;
mod clock_state;
mod containers;
mod dock;
mod drag_layers;
mod drag_merge;
mod end_groups;
mod ground;
mod group;
#[cfg(test)]
mod hive_gesture_tests;
mod drag_return;
mod drawn_reach;
mod hives;
mod hit_areas;
mod island_layers;
mod island_plan;
mod key_focus;
#[cfg(test)]
mod key_focus_tests;
mod layout;
#[cfg(test)]
mod layout_centred_tests;
#[cfg(test)]
mod layout_dock_tests;
#[cfg(test)]
mod layout_grid_fit_tests;
#[cfg(test)]
mod layout_grid_pointer_tests;
#[cfg(test)]
mod layout_grid_tests;
#[cfg(test)]
mod layout_history_tests;
#[cfg(test)]
mod layout_media_place_tests;
#[cfg(test)]
mod layout_metric_tests;
#[cfg(test)]
mod layout_padding_tests;
#[cfg(test)]
mod layout_status_tests;
#[cfg(test)]
mod layout_tray_tests;
#[cfg(test)]
pub(in crate::ui) mod layout_tests;
#[cfg(test)]
mod layout_vertical_tests;
mod list_layers;
mod media_fit;
#[cfg(test)]
mod media_fit_tests;
mod media_pointer;
mod member_underline;
mod metrics;
mod module_order;
mod on_glass;
mod paint;
mod plan;
mod plates;
mod pointer;
mod pop_out_shape;
mod record_dot;
#[cfg(test)]
mod record_dot_tests;
mod reveal;
mod samples;
mod shell_state;
mod sliver;
mod spec;
mod start_anchor;
mod start_sample;
mod status_input;
mod status_paint;
mod status_state;
mod top_bar;
#[cfg(test)]
mod top_bar_tests;
mod tray;
mod tray_grid;
mod veil;
mod window_list;
mod window_list_bar;
#[cfg(test)]
mod window_list_own_tests;
#[cfg(test)]
mod window_list_pointer_tests;
#[cfg(test)]
mod window_list_tests;
mod zones;

// -- Std Imports --
use std::{cell::{Cell, RefCell}, rc::Rc, time::Instant};

// -- Crate Imports --
use crate::locale::Catalog;
use crate::render::LogicalSize;
use crate::render::theme::GlassBar;
use crate::ui::glyphs::LoadingBoxes;
use crate::ui::widget::Widget;
use zones::build_zones;
use crate::ui::widgets::{ClockReading, StartPicture, TelemetryCells};
use layout::{BarLayout, WidgetPath, Zone};
use pointer::InteractionState;

pub(in crate::ui) use dock::{DOCK_GROWN, dock_logo_side, dock_tile_shape};
pub use dock::{DOCK_REACH, Magnify, PointerPlace};
pub use metrics::band_thickness;
pub(in crate::ui) use metrics::TOP_CLOCK_ALONE;
pub use drag_merge::{MergeDrop, MergeTarget};
pub use key_focus::KeyMove;
pub use pointer::{InputOutcome, PointerEvent, StartAnchor};
pub use media_fit::MediaFit;
pub(crate) use media_fit::{media_button, title_area};
pub use status_input::{StatusGesture, StatusPointer};
pub use status_state::StatusImage;
pub use tray::{TRAY_ICON, TrayCellShown, TrayHit, TrayShown, draw_lifted_tray_icon, tray_picture_key};
pub(in crate::ui) use tray::{draw_drop_marker as draw_tray_drop_marker, draw_tray_picture, draw_unreadable as draw_unreadable_picture};
pub use spec::{BarLook, BarSpec, Density, ModuleKind, Orientation, WidgetFrame};
pub use veil::BarPainter;
pub use start_sample::{StartSample, StartSlice, StartView};
pub use hives::{HiveFace, HiveSegment, hive_monograms};
pub(in crate::ui) use hives::draw_hive_mark;
pub(in crate::ui) use on_glass::draw_glass_rim;
#[cfg(test)]
pub(in crate::ui) use on_glass::{png, wallpaper};
pub use window_list::{
    CallKind, CallShown, LaneState, MemberRow, OverlayShown, ProgressShown, SlotBadge, SlotFace, WindowChild,
    WindowListView, WindowSlot, overlay_picture_key, progress_percent,
};
pub(in crate::ui) use window_list::{
    CallPlate, LABEL_NARROWEST, LaneLook, LaneTrack, call_fill, call_plate, corner_rect, draw_call_plate, draw_lane, draw_overlay, lane_matches, overlay_opacity,
};
pub use window_list_bar::WindowButtonHit;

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
    /// The element the keyboard is on, while the bar holds it.
    key_focus: Option<key_focus::KeyFocus>,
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
    /// The clock's shared state: the event its date line names, the world
    /// clocks' readings, and whether its calendar is open.
    clock_state: clock_state::ClockState,
    window_list: window_list::WindowListState,
    list_layers: list_layers::ListLayers,
    underline: member_underline::MemberUnderline,
    /// A press on a window button, and the reorder drag it became.
    drag: button_drag::ButtonDrag,
    /// What the wheel and the middle button left on a status element.
    status_hold: status_input::StatusHold,
    /// The sound and the session the status elements show.
    status: status_state::StatusState,
    /// Windows that want attention with no button on any bar: the count on
    /// the Start button's logo.
    start_attention: Rc<Cell<usize>>,
    /// The person's own picture on the Start button.
    start_picture: Rc<RefCell<Option<StartPicture>>>,
    /// The window buttons' icons on their way, and their spinners.
    loading: LoadingBoxes,
    /// The startup reveal's run, once it was asked for; none at 0.
    reveal: u64,
    /// When it was asked for.
    reveal_from: Option<Instant>,
    /// What the apps' badges draw with.
    badges: badge_state::BadgeState,
    /// What holds a centred group still, and its glide.
    group: group::GroupMotion,
    /// How the dock's icons grow under the pointer; at rest on any other bar.
    magnifier: dock::Magnifier,
    spread: dock::Spread,
    /// What it draws with while its window has glass.
    glass: Option<Rc<GlassBar>>,
    /// Another window draws the ground under it.
    ground_lent: bool,
}

fn zone_index(zone: Zone) -> usize {
    match zone {
        Zone::Start => 0,
        Zone::Center => 1,
        Zone::End => 2,
    }
}

impl Bar {
    pub fn new(spec: BarSpec, catalog: &'static Catalog) -> Bar {
        let telemetry = TelemetryCells::new();
        let clock = Rc::new(Cell::new(None));
        let start_attention = Rc::new(Cell::new(0));
        let start_picture = Rc::new(RefCell::new(None));
        let clock_state = clock_state::ClockState::default();
        let status = status_state::StatusState::default();
        let zones = build_zones(
            &spec,
            &telemetry,
            (&clock, &clock_state),
            (&start_attention, &start_picture),
            &status,
        );
        Bar {
            spec,
            catalog,
            zones,
            interaction: InteractionState::default(),
            key_focus: None,
            veil: veil::BarVeil::default(),
            start_open: false,
            floating: false,
            island_layers: island_layers::IslandLayers::default(),
            layout: BarLayout::default(),
            bar_size: LogicalSize { width: 0.0, height: 0.0 },
            telemetry,
            clock,
            clock_state,
            window_list: window_list::WindowListState::default(),
            list_layers: list_layers::ListLayers::default(),
            underline: member_underline::MemberUnderline::default(),
            drag: button_drag::ButtonDrag::default(),
            status_hold: status_input::StatusHold::default(),
            status,
            start_attention,
            start_picture,
            loading: LoadingBoxes::default(),
            reveal: 0,
            reveal_from: None,
            badges: badge_state::BadgeState::default(),
            group: group::GroupMotion::default(),
            magnifier: dock::Magnifier::default(),
            spread: dock::Spread::default(),
            glass: None,
            ground_lent: false,
        }
    }

    /// Take a new spec after a settings change. Hover, press, and the last
    /// layout belong to a look that is gone; the samples and Start's open
    /// state are kept.
    pub fn apply(&mut self, spec: BarSpec) {
        if spec.lineup != self.spec.lineup {
            self.rebuild_zones(&spec);
        }
        self.spec = BarSpec { language_pair: self.spec.language_pair, ..spec };
        self.interaction = InteractionState::default();
        self.layout = BarLayout::default();
        self.magnifier.forget();
        self.follow_list_hold();
    }

    /// Build the zones' widgets again for `spec`.
    fn rebuild_zones(&mut self, spec: &BarSpec) {
        let start = (&self.start_attention, &self.start_picture);
        let clock = (&self.clock, &self.clock_state);
        self.zones = build_zones(spec, &self.telemetry, clock, start, &self.status);
    }

    fn widget_at(&self, path: WidgetPath) -> Option<&dyn Widget> {
        self.zones[zone_index(path.zone)]
            .get(path.index)
            .map(|(_, widget)| widget.as_ref())
    }
}
