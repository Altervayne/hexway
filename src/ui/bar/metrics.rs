//! The bar's fixed metrics, in DIPs: every band, margin, container, and
//! footprint the layout places, per form, density, and width class. Nothing on
//! the bar is sized by its content, so a changing value never moves a
//! neighbour.

// -- Crate Imports --
use super::spec::{BarSpec, Density, ModuleKind, Orientation};
use crate::config::{BarModule, BarWidth, DockEdge, StartButtonSearch};
use crate::ui::status::IndicatorKind;
use crate::ui::widgets::indicator::two_lines_fit;
use crate::ui::widgets::{cluster_main, telemetry_main};

/// The gap between two groups; a premium hairline sits at its centre.
pub(super) const GROUP_GAP: f32 = 16.0;
/// The gap between two islands.
pub(super) const ISLAND_GAP: f32 = 8.0;
/// A docked console group plate's corner cut, and how far it reaches past its
/// elements along the bar.
pub(super) const GROUP_PLATE_CUT: f32 = 8.0;
pub(super) const GROUP_PLATE_REACH: f32 = 4.0;
/// A premium island's corner radius, and every island hexagon's point depth.
pub(super) const ISLAND_RADIUS: f32 = 12.0;
pub(super) const ISLAND_POINT_DEPTH: f32 = 12.0;
/// How far the Start element sits inside its island on every side.
pub(super) const START_ISLAND_INSET: f32 = 2.0;
/// The length of a separator across a horizontal bar.
pub(super) const SEPARATOR_LENGTH: f32 = 16.0;
/// Half the middle a main screen's top bar keeps empty: 132 across, and 18
/// beside each end of it.
pub(super) const RESERVE_HALF: f32 = 132.0 / 2.0 + 18.0;
/// The margin at each end of a top bar.
const TOP_BAR_MARGIN: f32 = 12.0;
/// A top bar's clock with its time alone.
pub(crate) const TOP_CLOCK_ALONE: f32 = 80.0;

/// The band of a left or right bar, by width class.
const SLIM_VERTICAL_BAND: f32 = 56.0;
const WIDE_VERTICAL_BAND: f32 = 240.0;

/// The cross-axis size of a bar's band, in DIPs: its thickness on a top or
/// bottom edge, its width class on a left or right one.
pub fn band_thickness(edge: DockEdge, thickness_logical_pixels: f32, width: BarWidth) -> f32 {
    match (edge.is_horizontal(), width) {
        (true, _) => thickness_logical_pixels,
        (false, BarWidth::Slim) => SLIM_VERTICAL_BAND,
        (false, BarWidth::Wide) => WIDE_VERTICAL_BAND,
    }
}

// ###############
// # Cross frame #
// ###############

/// Where things sit across one bar, measured from the screen edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CrossFrame {
    /// The band the metrics are drawn for. Extra thickness beyond it is split
    /// evenly on both sides.
    pub(super) designed_band: f32,
    /// A docked plate or an island: its cross size and its distance from the
    /// screen edge within the designed band.
    pub(super) container_cross: f32,
    pub(super) container_inset: f32,
    /// The cross size of a telemetry or clock element.
    pub(super) element_cross: f32,
    /// The space before the first element and after the last.
    pub(super) end_margin: f32,
    /// An island's padding along the bar.
    pub(super) island_padding: f32,
}

pub(super) fn cross_frame(spec: &BarSpec) -> CrossFrame {
    let band = band_thickness(spec.edge, spec.thickness, spec.vertical_width);
    let islands = spec.is_islands();
    let vertical_container = match spec.vertical_width {
        BarWidth::Slim => 40.0,
        BarWidth::Wide => 224.0,
    };
    let (designed_band, container_cross, container_inset, element_cross, premium_padding) =
        match (spec.orientation(), islands, spec.density()) {
            (Orientation::Horizontal, false, Density::Comfortable) => (48.0, 40.0, 4.0, 40.0, 0.0),
            (Orientation::Horizontal, false, Density::Compact) => (40.0, 32.0, 4.0, 32.0, 0.0),
            (Orientation::Horizontal, false, Density::Thin) => (32.0, 28.0, 2.0, 28.0, 0.0),
            (Orientation::Horizontal, true, Density::Comfortable) => (48.0, 40.0, 6.0, 32.0, 4.0),
            (Orientation::Horizontal, true, Density::Compact) => (40.0, 32.0, 4.0, 28.0, 4.0),
            (Orientation::Horizontal, true, Density::Thin) => (32.0, 28.0, 2.0, 24.0, 4.0),
            (Orientation::Vertical, false, _) => {
                (band, vertical_container, 8.0, vertical_container, 0.0)
            }
            (Orientation::Vertical, true, _) => {
                (band, vertical_container + 8.0, 6.0, vertical_container, 4.0)
            }
        };
    // Islands keep their outer margin at the ends too; docked content sits 8 in.
    let end_margin = match () {
        () if islands => container_inset,
        () if spec.is_top_bar() => TOP_BAR_MARGIN,
        () => 8.0,
    };
    let island_padding = if spec.is_console() {
        16.0
    } else {
        premium_padding
    };
    CrossFrame {
        designed_band,
        container_cross,
        container_inset,
        element_cross,
        end_margin,
        island_padding,
    }
}

// ##############
// # Footprints #
// ##############

/// The Start island's extent along the bar.
pub(super) fn start_island_main(spec: &BarSpec, compact: bool) -> f32 {
    match spec.orientation() {
        Orientation::Horizontal if compact => 56.0,
        Orientation::Horizontal => 236.0,
        Orientation::Vertical if spec.is_wide() => 40.0,
        Orientation::Vertical if spec.hexagon_start() => 64.0,
        Orientation::Vertical => 48.0,
    }
}

/// An element's extent along the bar, or `None` for a module with nothing to
/// draw yet. `compact` asks for the Start button's compact form.
pub(super) fn footprint(kind: ModuleKind, spec: &BarSpec, compact: bool) -> Option<f32> {
    let horizontal = spec.orientation() == Orientation::Horizontal;
    let main = match kind {
        ModuleKind::StartButton if spec.is_islands() => {
            start_island_main(spec, compact) - START_ISLAND_INSET * 2.0
        }
        ModuleKind::StartButton if horizontal && compact => cross_frame(spec).container_cross,
        ModuleKind::StartButton if horizontal => 220.0,
        ModuleKind::StartButton => 40.0,
        ModuleKind::Telemetry => telemetry_main(spec),
        ModuleKind::Clock if spec.is_top_bar() => top_clock_main(spec),
        ModuleKind::Clock if horizontal => match (spec.is_islands(), spec.shows_seconds()) {
            (true, true) => 148.0,
            (true, false) => 120.0,
            (false, true) => 88.0,
            (false, false) if spec.density() == Density::Thin => 64.0,
            (false, false) => 80.0,
        },
        ModuleKind::Clock if spec.is_wide() => 64.0,
        ModuleKind::Clock => 52.0,
        ModuleKind::WorldClocks(count) => f32::from(count) * world_clock_main(spec),
        // The cluster's glyphs on one plate, by how many show.
        ModuleKind::QuickSettings => cluster_main(spec, spec.status_icons.count()),
        // A square cell by the clock, or a Wide row.
        ModuleKind::Bell | ModuleKind::History if horizontal => cross_frame(spec).element_cross,
        ModuleKind::Bell | ModuleKind::History => 40.0,
        ModuleKind::Indicator(kind) => indicator_main(spec, kind),
        // A tray cell and the recording dot's cell are an indicator's.
        ModuleKind::TrayChevron | ModuleKind::TrayIcon(_) | ModuleKind::RecordingDot => {
            indicator_main(spec, IndicatorKind::Microphone)
        }
        ModuleKind::Chip(_, size) => f32::from(size.full),
        ModuleKind::AppName(full) | ModuleKind::AppEntry(_, full) | ModuleKind::AppRest(full) => f32::from(full),
        // The media controls sit in the centre zone, at the ladder's length.
        ModuleKind::WindowList | ModuleKind::Media => return None,
    };
    Some(main)
}

/// A top bar's clock, the date before the time on one line: wider with
/// seconds, narrower with one of the two alone.
fn top_clock_main(spec: &BarSpec) -> f32 {
    match (spec.shows(BarModule::Date), spec.shows(BarModule::Clock), spec.shows_seconds()) {
        (true, true, false) => 144.0,
        (true, true, true) => 168.0,
        (true, false, _) => 96.0,
        _ => TOP_CLOCK_ALONE,
    }
}

/// One world clock's extent along the bar: the time over the place on a
/// docked bar 40 DIP or more, one line on the others, a slim cell, a Wide row.
fn world_clock_main(spec: &BarSpec) -> f32 {
    match spec.orientation() {
        Orientation::Vertical if spec.is_wide() => 28.0,
        Orientation::Vertical => 36.0,
        Orientation::Horizontal if !spec.is_islands() && spec.density() != Density::Thin => 64.0,
        Orientation::Horizontal => 96.0,
    }
}

/// The language's cell on a bar too low for two lines, holding "ENG US2".
const LANGUAGE_PAIR_MAIN: f32 = 56.0;

/// One indicator's cell along the bar: a tray cell, wider for the input
/// language's letters; a slim cell or a Wide row on a side bar.
fn indicator_main(spec: &BarSpec, kind: IndicatorKind) -> f32 {
    let language = kind == IndicatorKind::Language;
    // One line for the letters and the keyboard: the same width whichever is in use.
    let low = spec.orientation() == Orientation::Horizontal && !two_lines_fit(cross_frame(spec).element_cross);
    if language && spec.language_pair && low {
        return LANGUAGE_PAIR_MAIN;
    }
    match (spec.orientation(), spec.is_islands(), spec.density()) {
        (Orientation::Vertical, ..) => 28.0,
        (Orientation::Horizontal, false, Density::Comfortable) => if language { 40.0 } else { 32.0 },
        (Orientation::Horizontal, false, Density::Compact) => if language { 36.0 } else { 28.0 },
        (Orientation::Horizontal, true, Density::Comfortable | Density::Compact) => if language { 36.0 } else { 28.0 },
        (Orientation::Horizontal, _, Density::Thin) => if language { 32.0 } else { 24.0 },
    }
}

/// The gap between two indicator cells: a docked horizontal bar spaces them
/// as its window buttons, every other bar abuts them.
pub(super) fn indicator_gap(spec: &BarSpec) -> f32 {
    if spec.orientation() == Orientation::Horizontal && !spec.is_islands() { 4.0 } else { 0.0 }
}

/// Whether the Start button is compact however long the bar is: a slim bar
/// has no room for the field, and the field may be turned off.
pub(super) fn start_always_compact(spec: &BarSpec) -> bool {
    spec.is_slim() || spec.start_search == StartButtonSearch::Off
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::band_thickness;
    use crate::config::{BarWidth, DockEdge};

    #[test]
    fn a_vertical_band_takes_its_width_class_and_never_the_thickness() {
        for width in [BarWidth::Slim, BarWidth::Wide] {
            assert_eq!(band_thickness(DockEdge::Top, 40.0, width), 40.0);
            assert_eq!(band_thickness(DockEdge::Bottom, 48.0, width), 48.0);
        }
        for edge in [DockEdge::Left, DockEdge::Right] {
            assert_eq!(band_thickness(edge, 48.0, BarWidth::Slim), 56.0);
            assert_eq!(band_thickness(edge, 32.0, BarWidth::Wide), 240.0);
        }
    }
}
