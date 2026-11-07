//! The islands half of a placement: the Start island at the bar's start, or
//! at the head of a centred group, and the End zone's islands packed back
//! from its end. A horizontal console bar gives telemetry an island of its
//! own, textured, and the recording dot one too, whatever follows it; every
//! other island holds its zone's groups with a group gap between them.

// -- Crate Imports --
use super::axis_rect::AxisRect;
use super::end_groups::{group_main, is_dot_group};
use super::layout::{ContainerKind, IslandShape};
use super::metrics::{GROUP_GAP, ISLAND_GAP, START_ISLAND_INSET, start_island_main};
use super::plan::{Item, Plan, PlanContext};
use super::spec::{ModuleKind, Orientation};
use super::tray_grid::{grid_main, is_grid_group, place_grid};

impl Plan {
    /// The Start zone's islands, packed from `from`: the bar's start, or
    /// where a centred group begins.
    pub(super) fn place_start_islands(&mut self, context: &PlanContext<'_>, items: &[Item], from: f32) {
        let PlanContext {
            spec,
            frame,
            compact,
            ..
        } = *context;
        let offset = context.offset();
        let shape = match (spec.hexagon_start(), spec.is_slim()) {
            (false, _) => IslandShape::Round,
            (true, true) => IslandShape::VerticalHexagon,
            (true, false) => IslandShape::Hexagon,
        };
        let mut cursor = from;
        for item in items {
            let island = AxisRect {
                main: cursor,
                main_length: start_island_main(spec, compact),
                cross: offset + frame.container_inset,
                cross_length: frame.container_cross,
            };
            self.containers.push((
                ContainerKind::Island {
                    shape,
                    textured: false,
                },
                island,
            ));
            let container = self.containers.len() - 1;
            self.elements
                .push((*item, island.inset(START_ISLAND_INSET), container, compact));
            self.start_end = island.main_end();
            cursor = island.main_end() + ISLAND_GAP;
        }
    }

    pub(super) fn place_end_islands(&mut self, context: &PlanContext<'_>, groups: &[Vec<Item>]) {
        let PlanContext {
            spec,
            frame,
            length,
            ..
        } = *context;
        let offset = context.offset();
        let element_cross = context.element_cross();
        let footprint_of = |item: &Item| context.footprint_of(item);
        let horizontal = spec.orientation() == Orientation::Horizontal;
        // A horizontal console bar gives the recording dot an island of its
        // own, and telemetry one too when more follows it.
        let apart = spec.is_console() && horizontal;
        let (dot, rest) = groups.split_at(usize::from(apart && groups.first().is_some_and(|group| is_dot_group(group))));
        let split = apart
            && rest.len() > 1
            && rest[0]
                .iter()
                .any(|item| item.module.kind == ModuleKind::Telemetry);
        let mut islands: Vec<&[Vec<Item>]> = Vec::new();
        if !dot.is_empty() {
            islands.push(dot);
        }
        if split {
            islands.extend([&rest[..1], &rest[1..]]);
        } else if !rest.is_empty() {
            islands.push(rest);
        }
        let shape = match (spec.is_console(), horizontal) {
            (false, _) => IslandShape::Round,
            (true, true) => IslandShape::Hexagon,
            (true, false) => IslandShape::VerticalHexagon,
        };
        let mut cursor = length - frame.end_margin;
        for island_groups in islands.iter().rev() {
            let inner: f32 = island_groups.iter().map(|group| group_main(spec, group, &footprint_of)).sum::<f32>()
                + GROUP_GAP * island_groups.len().saturating_sub(1) as f32;
            let island = AxisRect {
                main: cursor - inner - frame.island_padding * 2.0,
                main_length: inner + frame.island_padding * 2.0,
                cross: offset + frame.container_inset,
                cross_length: frame.container_cross,
            };
            let textured = spec.is_console()
                && horizontal
                && island_groups
                    .iter()
                    .flatten()
                    .all(|item| item.module.kind == ModuleKind::Telemetry);
            self.containers
                .push((ContainerKind::Island { shape, textured }, island));
            let container = self.containers.len() - 1;
            let mut element_main = island.main + frame.island_padding;
            for (group_index, group) in island_groups.iter().enumerate() {
                if group_index > 0 && !spec.is_console() {
                    self.push_separator(spec, frame, element_main - GROUP_GAP / 2.0, element_cross);
                }
                if is_grid_group(spec, group) {
                    let column = (element_cross, frame.element_cross);
                    let (placed, hits) = place_grid(element_main, column, spec.edge, context.band, group);
                    self.elements.extend(placed.into_iter().map(|(item, rect)| (item, rect, container, false)));
                    self.grid_hits.extend(hits);
                    element_main += grid_main(group.len()) + GROUP_GAP;
                    continue;
                }
                for item in group {
                    // A horizontal console island stacks telemetry across its
                    // whole inner height, not just the plate's.
                    let (cross, cross_length) =
                        if spec.is_console() && horizontal && item.module.kind == ModuleKind::Telemetry {
                            (
                                island.cross + START_ISLAND_INSET,
                                island.cross_length - START_ISLAND_INSET * 2.0,
                            )
                        } else {
                            (element_cross, frame.element_cross)
                        };
                    let rect = AxisRect {
                        main: element_main,
                        main_length: footprint_of(item),
                        cross,
                        cross_length,
                    };
                    self.elements.push((*item, rect, container, false));
                    element_main = rect.main_end();
                }
                element_main += GROUP_GAP;
            }
            self.end_start = island.main;
            cursor = island.main - ISLAND_GAP;
        }
    }
}
