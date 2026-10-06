//! The bar's zone layout: three zones along the main axis, packed with a simple
//! taskbar algorithm. All math is written in main/cross axis terms, so one
//! implementation serves horizontal bars (top/bottom edges) and vertical bars
//! (left/right edges) alike.

// -- Crate Imports --
use crate::config::{BarWidth, DockEdge};
use crate::render::{LogicalRect, LogicalSize, MeasureContext};
use crate::ui::widget::Widget;

// ===================
//  Spacing, in DIPs: padding at each end of the bar, and the gap between two
//  adjacent widgets within a zone.
// ===================
const EDGE_PADDING: f32 = 8.0;
const WIDGET_GAP: f32 = 8.0;

// ===================
//  The band of a left or right bar, by width class, in DIPs. A vertical bar
//  never takes a thickness.
// ===================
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
// # Orientation #
// ###############

/// Which way a bar runs. The main axis is the bar's length, the cross axis its
/// thickness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    /// Top/bottom edges: main = x, cross = y.
    Horizontal,
    /// Left/right edges: main = y, cross = x.
    Vertical,
}

impl From<DockEdge> for Orientation {
    fn from(edge: DockEdge) -> Self {
        match edge {
            DockEdge::Top | DockEdge::Bottom => Orientation::Horizontal,
            DockEdge::Left | DockEdge::Right => Orientation::Vertical,
        }
    }
}

impl Orientation {
    /// The bar's extent along the main axis.
    fn main_extent(self, size: LogicalSize) -> f32 {
        match self {
            Orientation::Horizontal => size.width,
            Orientation::Vertical => size.height,
        }
    }

    /// The bar's extent along the cross axis (its thickness).
    fn cross_extent(self, size: LogicalSize) -> f32 {
        match self {
            Orientation::Horizontal => size.height,
            Orientation::Vertical => size.width,
        }
    }

    /// Build a bar-local rectangle from main/cross axis positions and extents.
    fn rect_from_axes(
        self,
        main_start: f32,
        main_extent: f32,
        cross_start: f32,
        cross_extent: f32,
    ) -> LogicalRect {
        match self {
            Orientation::Horizontal => LogicalRect {
                left: main_start,
                top: cross_start,
                right: main_start + main_extent,
                bottom: cross_start + cross_extent,
            },
            Orientation::Vertical => LogicalRect {
                left: cross_start,
                top: main_start,
                right: cross_start + cross_extent,
                bottom: main_start + main_extent,
            },
        }
    }
}

// #########
// # Zones #
// #########

/// Where along the main axis a zone's widgets sit. Orientation-neutral: on a
/// horizontal bar Start is left and End is right; on a vertical bar Start is top
/// and End is bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Start,
    Center,
    End,
}

// ###############
// # Widget path #
// ###############

/// A stable identity for a placed widget: its zone and its index within that
/// zone. Derived from the layout, so it needs no per-widget id or pointer
/// identity, and it stays valid because the widget set is fixed for a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WidgetPath {
    pub zone: Zone,
    pub index: usize,
}

// ##########
// # Layout #
// ##########

/// A widget's assigned position for one frame, tagged with its layout identity
/// so a hit-test can name the widget it resolves to.
pub struct PlacedWidget<'widgets> {
    pub path: WidgetPath,
    pub widget: &'widgets dyn Widget,
    pub bounds: LogicalRect,
}

/// Measure and place every widget of the three zones within a bar of
/// `bar_size`. Widgets are packed along the main axis and centered on the cross
/// axis. Zone overflow is not handled.
pub fn place_widgets<'widgets>(
    orientation: Orientation,
    bar_size: LogicalSize,
    measure_context: &MeasureContext<'_>,
    start_widgets: &'widgets [Box<dyn Widget>],
    center_widgets: &'widgets [Box<dyn Widget>],
    end_widgets: &'widgets [Box<dyn Widget>],
) -> Vec<PlacedWidget<'widgets>> {
    let bar_main_extent = orientation.main_extent(bar_size);
    let bar_cross_extent = orientation.cross_extent(bar_size);

    let start_sizes = measure_zone(orientation, start_widgets, measure_context, bar_cross_extent);
    let center_sizes = measure_zone(orientation, center_widgets, measure_context, bar_cross_extent);
    let end_sizes = measure_zone(orientation, end_widgets, measure_context, bar_cross_extent);

    // ==================
    //  Each zone's own starting offset along the main axis: Start packs from the
    //  start edge, End packs back from the end edge, Center centers its block.
    // ==================
    let start_origin = EDGE_PADDING;
    let end_origin = bar_main_extent - EDGE_PADDING - packed_extent(orientation, &end_sizes);
    let center_origin = (bar_main_extent - packed_extent(orientation, &center_sizes)) / 2.0;

    let mut placed = Vec::new();
    place_zone(
        orientation,
        Zone::Start,
        start_widgets,
        &start_sizes,
        start_origin,
        bar_cross_extent,
        &mut placed,
    );
    place_zone(
        orientation,
        Zone::Center,
        center_widgets,
        &center_sizes,
        center_origin,
        bar_cross_extent,
        &mut placed,
    );
    place_zone(
        orientation,
        Zone::End,
        end_widgets,
        &end_sizes,
        end_origin,
        bar_cross_extent,
        &mut placed,
    );
    placed
}

/// Measure every widget in a zone against the bar's thickness.
fn measure_zone(
    orientation: Orientation,
    widgets: &[Box<dyn Widget>],
    measure_context: &MeasureContext<'_>,
    bar_cross_extent: f32,
) -> Vec<LogicalSize> {
    widgets
        .iter()
        .map(|widget| {
            let size = widget.measure(measure_context, bar_cross_extent);
            // Never exceed the bar's thickness on the cross axis.
            clamp_cross(orientation, size, bar_cross_extent)
        })
        .collect()
}

/// The total main-axis extent of a packed run of widgets, including the gaps.
fn packed_extent(orientation: Orientation, sizes: &[LogicalSize]) -> f32 {
    if sizes.is_empty() {
        return 0.0;
    }
    let gaps = WIDGET_GAP * (sizes.len() - 1) as f32;
    let extents: f32 = sizes
        .iter()
        .map(|size| orientation.main_extent(*size))
        .sum();
    extents + gaps
}

/// Lay one zone's widgets out from `main_origin`, centering each on the cross
/// axis, tagging each with its `WidgetPath`, and append them to `placed`.
fn place_zone<'widgets>(
    orientation: Orientation,
    zone: Zone,
    widgets: &'widgets [Box<dyn Widget>],
    sizes: &[LogicalSize],
    main_origin: f32,
    bar_cross_extent: f32,
    placed: &mut Vec<PlacedWidget<'widgets>>,
) {
    let mut main_cursor = main_origin;
    for (index, (widget, size)) in widgets.iter().zip(sizes.iter()).enumerate() {
        let main_extent = orientation.main_extent(*size);
        let cross_extent = orientation.cross_extent(*size);
        let cross_start = (bar_cross_extent - cross_extent) / 2.0;
        placed.push(PlacedWidget {
            path: WidgetPath { zone, index },
            widget: widget.as_ref(),
            bounds: orientation.rect_from_axes(main_cursor, main_extent, cross_start, cross_extent),
        });
        main_cursor += main_extent + WIDGET_GAP;
    }
}

/// Clamp a measured size so it never exceeds the bar's thickness.
fn clamp_cross(
    orientation: Orientation,
    size: LogicalSize,
    bar_cross_extent: f32,
) -> LogicalSize {
    match orientation {
        Orientation::Horizontal => LogicalSize {
            width: size.width,
            height: size.height.min(bar_cross_extent),
        },
        Orientation::Vertical => LogicalSize {
            width: size.width.min(bar_cross_extent),
            height: size.height,
        },
    }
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
