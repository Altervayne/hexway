//! The bar's layout: pure arithmetic over the fixed metrics, written in main
//! and cross axis terms so one pass serves all four edges. The Start zone packs
//! from the bar's start, or centres as one group with the windows, the End
//! zone's groups pack back from its end, and the middle stays empty. The far
//! end's margin is the Show desktop sliver. Cross positions are measured from
//! the screen edge, so a top bar is a bottom bar mirrored and a right bar a
//! left one. Positions are DPI-free; the primitives snap at draw time.

// -- Crate Imports --
use super::axis_rect::AxisRect;
use super::centred_group::GroupPlace;
use super::dock::{DockPlate, IconStep};
use super::hit_areas::{Span, WIDE_GAP_REACH, leading_reach, partition};
use super::media_fit::MediaFit;
use super::plan::Plan;
use super::spec::ModuleKind;
use crate::config::DockEdge;
use crate::render::{LogicalPoint, LogicalRect, ShapeAxis};

#[cfg(test)]
pub(super) use super::arrange::lay_out;
pub(super) use super::arrange::lay_out_zones;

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

/// What the layout knows of the tray: how many of its icons sit on the bar,
/// and whether any is hidden, so its chevron shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct TrayFit {
    pub(super) icons: usize,
    pub(super) hidden: bool,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ContainerKind {
    /// The whole band of a docked bar.
    Strip,
    /// A docked console group's chamfered plate.
    GroupPlate,
    Island {
        shape: IslandShape,
        textured: bool,
    },
    /// The dock's plate.
    DockPlate(DockPlate),
}

impl ContainerKind {
    /// Whether it stands off the screen's edge on its own: an island, or the
    /// dock's plate.
    pub(super) fn floats(self) -> bool {
        matches!(self, ContainerKind::Island { .. } | ContainerKind::DockPlate(_))
    }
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
    /// How much of the media controls shows, and the line their progress
    /// runs on along a horizontal bar's screen edge.
    pub(super) media_fit: MediaFit,
    pub(super) progress_line: Option<LogicalRect>,
    /// How many tray icons fold behind the chevron.
    pub(super) tray_fold: usize,
    /// Where a centred group landed.
    pub(super) group: Option<GroupPlace>,
}

impl BarLayout {
    /// The dock's plate and its icons' step, on a dock.
    pub(super) fn dock_plate(&self) -> Option<(LogicalRect, IconStep)> {
        self.containers.iter().find_map(|container| match container.kind {
            ContainerKind::DockPlate(dock) => Some((container.bounds, dock.step)),
            _ => None,
        })
    }

    /// How much the dock's plate floats: 1, down to none of it once it is a
    /// bar from side to side.
    pub(super) fn dock_floats(&self) -> f32 {
        let floats = self.containers.iter().find_map(|container| match container.kind {
            ContainerKind::DockPlate(dock) => Some(dock.floats()),
            _ => None,
        });
        floats.unwrap_or(1.0)
    }
}

// ##########
// # Finish #
// ##########

/// Map every rect onto the edge and partition the band into hit areas. The
/// far end's margin, `sliver` long, is the Show desktop sliver, apart from
/// every element's hit area; with no sliver the last hit area reaches the
/// far end. On a `centred` bar the start corner does
/// nothing: media there answer from their own plate or island, and a group
/// reaches into the empty stretch before it as into a gap. What ends short of
/// `floor`, a Start button in the corner, keeps its own hit area; no other
/// begins before it.
pub(super) fn finish(
    mut plan: Plan,
    edge: DockEdge,
    (length, band): (f32, f32),
    sliver: f32,
    (centred, floor): (bool, f32),
) -> BarLayout {
    // Stable: cells sharing a row stay in model order, left to right on both edges.
    plan.elements
        .sort_by(|first, second| first.1.main.total_cmp(&second.1.main));
    // The cells of one row share one span along the bar and one hit along it.
    let mut spans: Vec<Span> = Vec::new();
    let mut row_of: Vec<usize> = Vec::new();
    for (_, rect, _, _) in &plan.elements {
        let span = Span {
            start: rect.main,
            end: rect.main_end(),
        };
        if spans.last() != Some(&span) {
            spans.push(span);
        }
        row_of.push(spans.len() - 1);
    }
    let lead = match plan.elements.first() {
        Some((item, rect, container, _)) if centred && item.module.kind == ModuleKind::Media => {
            match plan.containers.get(*container) {
                Some((kind, bounds)) if *kind != ContainerKind::Strip => bounds.main,
                _ => rect.main,
            }
        }
        Some((_, rect, _, _)) if centred => leading_reach(rect.main),
        _ => 0.0,
    };
    let corner = spans.iter().take_while(|span| span.end <= floor).count();
    let mut row_hits = match spans[..corner].last() {
        Some(last) => partition(&spans[..corner], lead, last.end + WIDE_GAP_REACH),
        None => Vec::new(),
    };
    row_hits.extend(partition(&spans[corner..], lead.max(floor), length - sliver));
    let hits = row_of.iter().map(|row| row_hits[*row]);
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
                    let across = plan.grid_hits.iter().find(|(path, _)| *path == item.path);
                    let (near, far) = across.map_or((0.0, band), |(_, span)| (span.start, span.end));
                    AxisRect {
                        main: hit.start,
                        main_length: hit.end - hit.start,
                        cross: near,
                        cross_length: far - near,
                    }
                    .to_rect(edge, band)
                }),
                container: *container,
                compact: *compact,
            })
            .collect(),
        list_labelled: false,
        media_fit: MediaFit::Full,
        progress_line: None,
        tray_fold: 0,
        group: plan.group,
        show_desktop: (sliver > 0.0).then(|| {
            AxisRect {
                main: length - sliver,
                main_length: sliver,
                cross: 0.0,
                cross_length: band,
            }
            .to_rect(edge, band)
        }),
    }
}
