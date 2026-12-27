//! The dock's row: Start, then the hives, then the apps in the list's order,
//! Hexway's own windows among them, with a line after the last kept one and
//! between the groups, all on one centred plate. A row too long for the screen
//! steps the icons down twice, then folds apps into "+N": closed ones first,
//! then open ones that are kept, then the rest, each from the row's end. Start,
//! the hives, Hexway's own windows and the app in front stay, unless nothing
//! else is left to fold. What folds hangs on the apps' own order, never on a
//! drag's, so a row holds still while a button is dragged along it.

// -- Crate Imports --
use super::metrics::{DockPlate, EDGE_GAP, FOOT, IconStep, PADDING, SEPARATOR_ROOM, SIDE_ROOM};
use crate::render::{LogicalPoint, LogicalSize, ShapeAxis};
use crate::ui::bar::axis_rect::AxisRect;
use crate::ui::bar::centred_group::{CentredRun, GRID, GroupPlace};
use crate::ui::bar::hit_areas::{Span, partition};
use crate::ui::bar::layout::{BarLayout, Container, ContainerKind, LayoutModule, PlacedElement, Separator, WidgetPath, Zone};
use crate::ui::bar::spec::{BarSpec, ModuleKind};
use crate::ui::bar::window_list::{OVERFLOW_KEY, WindowListInput, WindowSlot};

/// How much shorter than the icon a separator is, half at each end.
const SEPARATOR_SHORT: f32 = 8.0;

// #########
// # Slots #
// #########

/// Which group of the row a slot sits in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Hive,
    /// An app: one kept on the dock, or there only while it is open.
    App { pinned: bool },
    /// One of Hexway's own windows.
    Own,
}

impl Group {
    /// Whether a drag moves its slots along the row.
    fn moves(&self) -> bool {
        !matches!(self, Group::Hive)
    }
}

/// What the dock's row needs of one slot of the window list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::bar) struct DockSlot {
    key: u64,
    group: Group,
    running: bool,
    front: bool,
}

impl DockSlot {
    pub(in crate::ui::bar) fn of(slot: &WindowSlot) -> DockSlot {
        let group = match (slot.hive.is_some(), slot.own) {
            (true, _) => Group::Hive,
            (false, true) => Group::Own,
            (false, false) => Group::App { pinned: slot.pinned },
        };
        DockSlot { key: slot.key, group, running: slot.windows > 0, front: slot.front }
    }

    /// Whether `pass` of the fold may take it.
    fn folds_in(&self, pass: FoldPass) -> bool {
        match (pass, self.group) {
            (FoldPass::Last, _) => true,
            (_, Group::Hive | Group::Own) => false,
            _ if self.front => false,
            (FoldPass::Closed, Group::App { .. }) => !self.running,
            (FoldPass::Pinned, Group::App { pinned }) => pinned,
            (FoldPass::Apps, Group::App { .. }) => true,
        }
    }
}

/// The order slots fold in; the last takes anything, on a screen with no
/// room for the others.
#[derive(Clone, Copy)]
enum FoldPass {
    Closed,
    Pinned,
    Apps,
    Last,
}

// #######
// # Row #
// #######

/// One place along the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Start,
    Slot(u64),
    /// The "+N" tile.
    More,
    Separator,
}

/// The row of `slots` in order, with Start when `start`, and the "+N" tile
/// when `folded`: after the kept apps, before the line that ends them, or
/// after the other apps when none is kept, before the own windows that end
/// the row.
fn row_of(start: bool, slots: &[DockSlot], folded: bool) -> Vec<Place> {
    let of = |wanted: fn(&Group) -> bool| -> Vec<Place> {
        slots.iter().filter(|slot| wanted(&slot.group)).map(|slot| Place::Slot(slot.key)).collect()
    };
    let hives = of(|group| matches!(group, Group::Hive));
    let mut kept = of(Group::moves);
    // A drag may have left kept apps after others: the line stands after the
    // last of them.
    let moving = slots.iter().filter(|slot| slot.group.moves());
    let pinned = moving.enumerate().filter(|(_, slot)| slot.group == Group::App { pinned: true }).last().map_or(0, |(at, _)| at + 1);
    let mut others = kept.split_off(pinned);
    if folded {
        if kept.is_empty() {
            let own = slots.iter().rev().take_while(|slot| slot.group == Group::Own).count();
            others.insert(others.len() - own, Place::More);
        } else {
            kept.push(Place::More);
        }
    }
    let head = if start { vec![Place::Start] } else { Vec::new() };
    let mut row = Vec::new();
    for group in [head, hives, kept, others].into_iter().filter(|group| !group.is_empty()) {
        if !row.is_empty() {
            row.push(Place::Separator);
        }
        row.extend(group);
    }
    row
}

/// How long the plate holding `row` is, its icons at `step`.
fn plate_length(row: &[Place], step: IconStep) -> f32 {
    let along = |place: &Place| if *place == Place::Separator { SEPARATOR_ROOM } else { step.cell() };
    PADDING * 2.0 + row.iter().map(along).sum::<f32>()
}

/// The row that fits `room`, and its icons' step.
fn fit(start: bool, slots: &[DockSlot], room: f32) -> (Vec<Place>, IconStep) {
    let whole = row_of(start, slots, false);
    for step in IconStep::ALL {
        if plate_length(&whole, step) <= room {
            return (whole, step);
        }
    }
    let mut shown = slots.to_vec();
    for pass in [FoldPass::Closed, FoldPass::Pinned, FoldPass::Apps, FoldPass::Last] {
        while let Some(at) = shown.iter().rposition(|slot| slot.folds_in(pass)) {
            shown.remove(at);
            let row = row_of(start, &shown, true);
            if plate_length(&row, IconStep::Small) <= room {
                return (row, IconStep::Small);
            }
        }
    }
    (row_of(start, &shown, !slots.is_empty()), IconStep::Small)
}

/// `row` with its apps in the order `keys` shows them: a drag moves the
/// buttons among their places, and the places stay.
fn in_shown_order(row: &mut [Place], slots: &[DockSlot], keys: &[u64]) {
    let moves = |key: u64| slots.iter().any(|slot| slot.key == key && slot.group.moves());
    let placed: Vec<usize> = (0..row.len()).filter(|at| matches!(row[*at], Place::Slot(key) if moves(key))).collect();
    let shown: Vec<Place> = keys.iter().map(|key| Place::Slot(*key)).filter(|place| placed.iter().any(|at| row[*at] == *place)).collect();
    if shown.len() == placed.len() {
        for (at, place) in placed.into_iter().zip(shown) {
            row[at] = place;
        }
    }
}

// ##########
// # Layout #
// ##########

/// Lay out a dock of `bar_size` showing the Start zone's modules `start` and
/// `list`. Everything else of a screen sits on its top bar.
pub(in crate::ui::bar) fn lay_out(spec: &BarSpec, bar_size: LogicalSize, start: &[LayoutModule], list: &WindowListInput) -> BarLayout {
    let index_of = |kind| start.iter().position(|module| module.kind == kind);
    let (start_index, list_index) = (index_of(ModuleKind::StartButton), index_of(ModuleKind::WindowList));
    let slots: &[DockSlot] = if list_index.is_some() { &list.dock } else { &[] };
    let (length, band) = (bar_size.width, bar_size.height);
    let (mut row, step) = fit(start_index.is_some(), slots, length - SIDE_ROOM * 2.0);
    if row.is_empty() {
        return BarLayout::default();
    }
    in_shown_order(&mut row, slots, &list.keys);
    // The plate's start lands on whole device pixels at every 25 percent, so
    // the cells do too, each alike.
    let plate_main = plate_length(&row, step);
    let plate = AxisRect {
        main: ((length - plate_main) / 2.0 / GRID).round() * GRID,
        main_length: plate_main,
        cross: EDGE_GAP,
        cross_length: step.plate_height(),
    };

    // ====================================================
    //  Cells and separators, along the row
    // ====================================================
    let mut cells: Vec<(WidgetPath, ModuleKind, AxisRect)> = Vec::new();
    let mut separators = Vec::new();
    let mut cursor = plate.main + PADDING;
    for place in &row {
        let (path, kind) = match *place {
            Place::Separator => {
                let line = AxisRect {
                    main: cursor + SEPARATOR_ROOM / 2.0,
                    main_length: 0.0,
                    cross: EDGE_GAP + FOOT + step.icon() / 2.0,
                    cross_length: 0.0,
                }
                .to_rect(spec.edge, band);
                separators.push(Separator {
                    center: LogicalPoint { x: line.left, y: line.top },
                    length: step.icon() - SEPARATOR_SHORT,
                    direction: ShapeAxis::Vertical,
                });
                cursor += SEPARATOR_ROOM;
                continue;
            }
            Place::Start => ((start_index, 0), ModuleKind::StartButton),
            Place::Slot(key) => ((list_index, key), ModuleKind::WindowList),
            Place::More => ((list_index, OVERFLOW_KEY), ModuleKind::WindowList),
        };
        let path = WidgetPath { zone: Zone::Start, index: path.0.unwrap_or_default(), item: path.1 };
        cells.push((path, kind, AxisRect { main: cursor, main_length: step.cell(), ..plate }));
        cursor += step.cell();
    }

    // ====================================================
    //  Hit areas: each column from the screen's edge to the plate's top
    // ====================================================
    let spans: Vec<Span> = cells.iter().map(|(_, _, cell)| Span { start: cell.main, end: cell.main_end() }).collect();
    let hits = partition(&spans, plate.main, plate.main_end());
    let elements = cells
        .into_iter()
        .zip(hits)
        .map(|((path, kind, cell), hit)| PlacedElement {
            path,
            kind,
            visual: cell.to_rect(spec.edge, band),
            hit: Some(
                AxisRect {
                    main: hit.start,
                    main_length: hit.end - hit.start,
                    cross: 0.0,
                    cross_length: EDGE_GAP + step.plate_height(),
                }
                .to_rect(spec.edge, band),
            ),
            container: 0,
            compact: true,
        })
        .collect();
    BarLayout {
        containers: vec![Container { kind: ContainerKind::DockPlate(DockPlate::floating(step)), bounds: plate.to_rect(spec.edge, band) }],
        separators,
        elements,
        group: Some(GroupPlace {
            start: plate.main,
            length: plate.main_length,
            run: CentredRun { start: SIDE_ROOM, end: length - SIDE_ROOM },
            clamped: false,
        }),
        ..BarLayout::default()
    }
}
