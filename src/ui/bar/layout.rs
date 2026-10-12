//! The bar's layout: pure arithmetic over the fixed metrics, written in main
//! and cross axis terms so one pass serves all four edges. The Start zone packs
//! from the bar's start, the End zone's groups pack back from its end, and the
//! middle stays empty. The far end's margin is the Show desktop sliver. Cross
//! positions are measured from the screen edge, so a top bar is a bottom bar
//! mirrored and a right bar a left one. Positions are DPI-free; the primitives
//! snap at draw time.

// -- Crate Imports --
use super::axis_rect::AxisRect;
use super::hit_areas::{Span, partition};
use super::metrics::{cross_frame, start_always_compact};
use super::plan::{Plan, PlanContext};
use super::spec::{BarSpec, ModuleKind, Orientation};
use super::window_list::WindowListInput;
use crate::config::DockEdge;
use crate::render::{LogicalPoint, LogicalRect, LogicalSize, ShapeAxis};

// #########
// # Zones #
// #########

/// Where along the main axis a zone's modules sit: on a horizontal bar Start
/// is left and End is right; on a vertical bar Start is top and End is bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Start,
    Center,
    End,
}

/// A stable identity for a placed element: its zone, its index within that
/// zone, and for one of a module's several elements (a window button) the
/// item's own key, so a hit-test names what it resolves to without pointer
/// identity and a closing window never hands its hover to a neighbour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WidgetPath {
    pub zone: Zone,
    pub index: usize,
    /// Zero for a module that is one element.
    pub item: u64,
}

/// A module as the layout sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LayoutModule {
    pub(super) kind: ModuleKind,
    /// Only an interactive element gets a hit area.
    pub(super) interactive: bool,
}

// ##########
// # Output #
// ##########

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IslandShape {
    Round,
    Hexagon,
    VerticalHexagon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ContainerKind {
    /// The whole band of a docked bar.
    Strip,
    /// A docked console group's chamfered plate.
    GroupPlate,
    Island {
        shape: IslandShape,
        textured: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Container {
    pub(super) kind: ContainerKind,
    pub(super) bounds: LogicalRect,
}

/// A hairline between two groups.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Separator {
    pub(super) center: LogicalPoint,
    pub(super) length: f32,
    /// The way the line runs.
    pub(super) direction: ShapeAxis,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PlacedElement {
    pub(super) path: WidgetPath,
    pub(super) kind: ModuleKind,
    pub(super) visual: LogicalRect,
    /// The band the element answers the pointer in; `None` when it does nothing.
    pub(super) hit: Option<LogicalRect>,
    /// The container the element sits in, by index.
    pub(super) container: usize,
    pub(super) compact: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct BarLayout {
    pub(super) containers: Vec<Container>,
    pub(super) separators: Vec<Separator>,
    pub(super) elements: Vec<PlacedElement>,
    /// The window buttons carry their titles.
    pub(super) list_labelled: bool,
    /// The Show desktop sliver in the bar's far corner.
    pub(super) show_desktop: Option<LogicalRect>,
}

// ##########
// # Layout #
// ##########

/// Lay out a bar of `bar_size`. `start` and `end` are the two zones' modules
/// in order; a module with no footprint is skipped. A bar too short for its
/// content collapses the Start field to its compact form first, then drops
/// telemetry, then the world clocks; the Start button and the clock always
/// stay.
pub(super) fn lay_out(
    spec: &BarSpec,
    bar_size: LogicalSize,
    start: &[LayoutModule],
    end: &[LayoutModule],
    window_list: &WindowListInput,
) -> BarLayout {
    let (length, band) = match spec.orientation() {
        Orientation::Horizontal => (bar_size.width, bar_size.height),
        Orientation::Vertical => (bar_size.height, bar_size.width),
    };
    let frame = cross_frame(spec);
    let mut compact = start_always_compact(spec);
    let mut drop_telemetry = false;
    let mut drop_world = false;
    loop {
        let context = PlanContext {
            spec,
            frame: &frame,
            length,
            band,
            compact,
            drop_telemetry,
            drop_world,
        };
        let mut plan = Plan::build(&context, start, end);
        if plan.fits() || (compact && drop_telemetry && drop_world) {
            // The window list fits the run the fixed modules leave and never
            // takes part in their ladder.
            let list_index = start
                .iter()
                .position(|module| module.kind == ModuleKind::WindowList);
            let fitted =
                list_index.and_then(|index| plan.place_window_list(&context, index, window_list));
            let mut layout = finish(plan, spec.edge, length, band, frame.end_margin);
            layout.list_labelled = spec.is_wide() || fitted.is_some_and(|fitted| fitted.labelled);
            return layout;
        }
        if drop_telemetry {
            drop_world = true;
        } else if compact {
            drop_telemetry = true;
        } else {
            compact = true;
        }
    }
}

/// Map every rect onto the edge and partition the band into hit areas. The
/// far end's margin, `sliver` long, is the Show desktop sliver, apart from
/// every element's hit area.
fn finish(mut plan: Plan, edge: DockEdge, length: f32, band: f32, sliver: f32) -> BarLayout {
    plan.elements
        .sort_by(|first, second| first.1.main.total_cmp(&second.1.main));
    let spans: Vec<Span> = plan
        .elements
        .iter()
        .map(|(_, rect, _, _)| Span {
            start: rect.main,
            end: rect.main_end(),
        })
        .collect();
    let hits = partition(&spans, length - sliver);
    let vertical = matches!(edge, DockEdge::Left | DockEdge::Right);
    BarLayout {
        containers: plan
            .containers
            .iter()
            .map(|(kind, rect)| Container {
                kind: *kind,
                bounds: rect.to_rect(edge, band),
            })
            .collect(),
        separators: plan
            .separators
            .iter()
            .map(|&(main, cross, length)| {
                let point = AxisRect {
                    main,
                    main_length: 0.0,
                    cross,
                    cross_length: 0.0,
                }
                .to_rect(edge, band);
                Separator {
                    center: LogicalPoint {
                        x: point.left,
                        y: point.top,
                    },
                    length,
                    direction: if vertical {
                        ShapeAxis::Horizontal
                    } else {
                        ShapeAxis::Vertical
                    },
                }
            })
            .collect(),
        elements: plan
            .elements
            .iter()
            .zip(hits)
            .map(|((item, rect, container, compact), hit)| PlacedElement {
                path: item.path,
                kind: item.module.kind,
                visual: rect.to_rect(edge, band),
                hit: item.module.interactive.then(|| {
                    AxisRect {
                        main: hit.start,
                        main_length: hit.end - hit.start,
                        cross: 0.0,
                        cross_length: band,
                    }
                    .to_rect(edge, band)
                }),
                container: *container,
                compact: *compact,
            })
            .collect(),
        list_labelled: false,
        show_desktop: Some(
            AxisRect {
                main: length - sliver,
                main_length: sliver,
                cross: 0.0,
                cross_length: band,
            }
            .to_rect(edge, band),
        ),
    }
}
