//! The layout's placement pass for one try: the Start zone packed from the
//! bar's start, the End zone's groups packed back from its end, as docked
//! plates or as islands, with separators between premium groups. Everything is
//! in axis terms; the layout maps it onto the edge.

// -- Crate Imports --
use super::axis_rect::AxisRect;
use super::layout::{ContainerKind, LayoutModule, WidgetPath, Zone};
use super::media_fit::{MediaFit, media_main};
use super::metrics::{
    CrossFrame, GROUP_GAP, GROUP_PLATE_REACH, ISLAND_GAP, SEPARATOR_LENGTH, footprint, indicator_gap,
};
use super::spec::{BarSpec, ModuleKind, Orientation};

/// What one placement try works from: the bar, its cross frame and size, and
/// the overflow steps taken so far.
#[derive(Clone, Copy)]
pub(super) struct PlanContext<'plan> {
    pub(super) spec: &'plan BarSpec,
    pub(super) frame: &'plan CrossFrame,
    pub(super) length: f32,
    pub(super) band: f32,
    /// The Start button is at its compact footprint.
    pub(super) compact: bool,
    /// Telemetry is left out to make room.
    pub(super) drop_telemetry: bool,
    /// The world clocks are left out to make room, after telemetry.
    pub(super) drop_world: bool,
    /// How much of the media controls shows; `None` when they take no room.
    pub(super) media: Option<MediaFit>,
    /// The room the window list keeps for one button and its "+N" tile;
    /// zero when it has nothing to show.
    pub(super) floor: f32,
    /// How many tray icons fold behind the chevron, and whether any is
    /// hidden: the chevron shows for either.
    pub(super) tray_fold: usize,
    pub(super) tray_hidden: bool,
}

impl PlanContext<'_> {
    /// Where the designed band starts across the real one.
    pub(super) fn offset(&self) -> f32 {
        (self.band - self.frame.designed_band) / 2.0
    }

    /// Where a telemetry or clock element starts across the bar: centred in
    /// its container.
    pub(super) fn element_cross(&self) -> f32 {
        let frame = self.frame;
        self.offset() + frame.container_inset + (frame.container_cross - frame.element_cross) / 2.0
    }

    pub(super) fn footprint_of(&self, item: &Item) -> f32 {
        footprint(item.module.kind, self.spec, self.compact).unwrap_or(0.0)
    }
}

/// One module bound for the bar, before placement.
#[derive(Clone, Copy)]
pub(super) struct Item {
    pub(super) path: WidgetPath,
    pub(super) module: LayoutModule,
}

/// Placement in axis terms, before the edge maps it to bar-local rects.
pub(super) struct Plan {
    pub(super) containers: Vec<(ContainerKind, AxisRect)>,
    /// Each separator's centre along and across the bar, and its length.
    pub(super) separators: Vec<(f32, f32, f32)>,
    /// Each element with its rect, its container's index, and whether it is
    /// at its compact footprint.
    pub(super) elements: Vec<(Item, AxisRect, usize, bool)>,
    /// Where the Start zone's content ends and the End zone's begins.
    pub(super) start_end: f32,
    pub(super) end_start: f32,
    /// The line the media controls' progress runs on, in axis terms.
    pub(super) progress_line: Option<AxisRect>,
}

impl Plan {
    pub(super) fn build(
        context: &PlanContext<'_>,
        start: &[LayoutModule],
        end: &[LayoutModule],
    ) -> Plan {
        let PlanContext {
            spec,
            frame,
            length,
            band,
            compact,
            drop_telemetry,
            drop_world,
            tray_fold,
            tray_hidden,
            ..
        } = *context;
        let mut plan = Plan {
            containers: Vec::new(),
            separators: Vec::new(),
            elements: Vec::new(),
            start_end: 0.0,
            end_start: length,
            progress_line: None,
        };
        let items = |zone: Zone, modules: &[LayoutModule]| -> Vec<Item> {
            modules
                .iter()
                .enumerate()
                .filter(|(_, module)| footprint(module.kind, spec, compact).is_some())
                .filter(|(_, module)| !(drop_telemetry && module.kind == ModuleKind::Telemetry))
                .filter(|(_, module)| !(drop_world && matches!(module.kind, ModuleKind::WorldClocks(_))))
                .filter(|(_, module)| match module.kind {
                    ModuleKind::TrayIcon(slot) => usize::from(slot) >= tray_fold,
                    ModuleKind::TrayChevron => tray_hidden || tray_fold > 0,
                    _ => true,
                })
                .map(|(index, module)| Item {
                    path: WidgetPath {
                        zone,
                        index,
                        item: 0,
                    },
                    module: *module,
                })
                .collect()
        };
        let start_items = items(Zone::Start, start);
        let groups = end_groups(items(Zone::End, end));
        let element_cross = context.element_cross();
        let footprint_of = |item: &Item| context.footprint_of(item);

        if spec.is_islands() {
            plan.place_start_islands(context, &start_items);
            plan.place_end_islands(context, &groups);
        } else {
            plan.containers.push((
                ContainerKind::Strip,
                AxisRect {
                    main: 0.0,
                    main_length: length,
                    cross: 0.0,
                    cross_length: band,
                },
            ));
            let mut cursor = frame.end_margin;
            for item in &start_items {
                let rect = AxisRect {
                    main: cursor,
                    main_length: footprint_of(item),
                    cross: element_cross,
                    cross_length: frame.element_cross,
                };
                plan.push_docked_group(spec, &[(*item, rect)], 0.0, compact);
                cursor = rect.main_end() + GROUP_GAP;
                plan.start_end = rect.main_end();
            }
            let cell_gap = indicator_gap(spec);
            let inner_gaps: f32 = groups.iter().map(|group| inner_gaps(group, cell_gap)).sum();
            let total: f32 = groups.iter().flatten().map(footprint_of).sum::<f32>()
                + inner_gaps
                + GROUP_GAP * groups.len().saturating_sub(1) as f32;
            let mut cursor = length - frame.end_margin - total;
            plan.end_start = cursor;
            for (group_index, group) in groups.iter().enumerate() {
                if group_index > 0 && !spec.is_console() {
                    plan.push_separator(spec, frame, cursor - GROUP_GAP / 2.0, element_cross);
                }
                let placed: Vec<(Item, AxisRect)> = group
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        if index > 0 && is_cell(item) && is_cell(&group[index - 1]) {
                            cursor += cell_gap;
                        }
                        let rect = AxisRect {
                            main: cursor,
                            main_length: footprint_of(item),
                            cross: element_cross,
                            cross_length: frame.element_cross,
                        };
                        cursor = rect.main_end();
                        (*item, rect)
                    })
                    .collect();
                plan.push_docked_group(spec, &placed, GROUP_PLATE_REACH, compact);
                cursor += GROUP_GAP;
            }
        }
        plan
    }

    /// Docked elements sit on the strip, or on their group's plate in console.
    fn push_docked_group(
        &mut self,
        spec: &BarSpec,
        placed: &[(Item, AxisRect)],
        reach: f32,
        compact: bool,
    ) {
        let (Some(first), Some(last)) = (placed.first(), placed.last()) else {
            return;
        };
        let mut container = 0;
        if spec.is_console() {
            self.containers.push((
                ContainerKind::GroupPlate,
                AxisRect {
                    main: first.1.main - reach,
                    main_length: last.1.main_end() - first.1.main + reach * 2.0,
                    cross: first.1.cross,
                    cross_length: first.1.cross_length,
                },
            ));
            container = self.containers.len() - 1;
        }
        for (item, rect) in placed {
            self.elements.push((*item, *rect, container, compact));
        }
    }

    pub(super) fn push_separator(
        &mut self,
        spec: &BarSpec,
        frame: &CrossFrame,
        main: f32,
        element_cross: f32,
    ) {
        let length = match spec.orientation() {
            Orientation::Horizontal => SEPARATOR_LENGTH,
            Orientation::Vertical if spec.is_wide() => frame.element_cross - 32.0,
            Orientation::Vertical if spec.is_islands() => 32.0,
            Orientation::Vertical => 24.0,
        };
        self.separators
            .push((main, element_cross + frame.element_cross / 2.0, length));
    }

    /// Whether the Start zone and the End zone keep at least a group gap
    /// apart, with the window list's floor and the media controls between
    /// them when they take room.
    pub(super) fn fits(&self, context: &PlanContext<'_>) -> bool {
        let spec = context.spec;
        let padding = context.frame.island_padding.max(4.0);
        let (list_margin, separation, media_padding) = if spec.is_islands() {
            (ISLAND_GAP + padding, ISLAND_GAP, context.frame.island_padding * 2.0)
        } else {
            (GROUP_GAP, GROUP_GAP, 0.0)
        };
        let list = if context.floor > 0.0 { list_margin * 2.0 + context.floor } else { 0.0 };
        let media = context.media.map_or(0.0, |fit| media_main(spec, fit) + media_padding + separation);
        let between = if list == 0.0 && media == 0.0 {
            GROUP_GAP
        } else if list == 0.0 {
            separation + media
        } else {
            list + media
        };
        self.start_end + between <= self.end_start
    }
}

/// Whether `item` is a cell of the tray group: the chevron, a tray icon, or
/// one of Hexway's indicators.
fn is_cell(item: &Item) -> bool {
    matches!(item.module.kind, ModuleKind::Indicator(_) | ModuleKind::TrayChevron | ModuleKind::TrayIcon(_))
}

/// The gaps between neighbouring cells of `group`, `gap` each.
fn inner_gaps(group: &[Item], gap: f32) -> f32 {
    group.windows(2).filter(|pair| is_cell(&pair[0]) && is_cell(&pair[1])).count() as f32 * gap
}

/// The End zone's groups, in the zone's order: telemetry makes a group,
/// the tray's cells and Hexway's indicators the tray's, the system modules (quick settings, the
/// clock, the Notifications element) another, and neighbours of one group
/// share it.
fn end_groups(items: Vec<Item>) -> Vec<Vec<Item>> {
    let group_of = |kind: ModuleKind| match kind {
        ModuleKind::Telemetry => 0,
        ModuleKind::Indicator(_) | ModuleKind::TrayChevron | ModuleKind::TrayIcon(_) => 1,
        _ => 2,
    };
    let mut groups: Vec<Vec<Item>> = Vec::new();
    for item in items {
        match groups.last_mut() {
            Some(group) if group_of(group[0].module.kind) == group_of(item.module.kind) => {
                group.push(item);
            }
            _ => groups.push(vec![item]),
        }
    }
    groups
}
