//! The Wide bar's tray grid in the layout: rows of seven 28 x 28 plates on a
//! 32 pitch from the same column on both edges, the group's length by rows,
//! the docked console plate around it, and a hit partition that stays exact
//! when cells share a row: disjoint, each holding its plate, the row seams
//! shared, the empty remainder of a part-filled row a miss.

// -- Crate Imports --
use super::layout::{BarLayout, LayoutModule, PlacedElement, TrayFit, lay_out_zones};
use super::layout_tests::{FORMS, STYLES, TOLERANCE, bar_size, inside, spec};
use super::spec::{BarSpec, ModuleKind};
use super::window_list::WindowListInput;
use crate::config::{BarWidth, DockEdge};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::status::IndicatorKind;

/// Cell counts around the row breaks.
pub(super) const COUNTS: [usize; 7] = [1, 5, 7, 8, 14, 15, 18];
const BAND: f32 = 240.0;

fn module(kind: ModuleKind) -> LayoutModule {
    LayoutModule { kind, interactive: kind != ModuleKind::Telemetry }
}

/// A Wide bar's End zone: telemetry, a tray of `cells` cells (the chevron,
/// icons, one indicator), the clock.
pub(super) fn end(cells: usize) -> Vec<LayoutModule> {
    let mut end = vec![module(ModuleKind::Telemetry), module(ModuleKind::TrayChevron)];
    end.extend((0..cells.saturating_sub(2)).map(|slot| module(ModuleKind::TrayIcon(slot as u8))));
    if cells > 1 {
        end.push(module(ModuleKind::Indicator(IndicatorKind::Microphone)));
    }
    end.push(module(ModuleKind::Clock));
    end
}

pub(super) fn lay(look: &BarSpec, height: f32, cells: usize) -> BarLayout {
    let size = bar_size(look, 1920.0, height);
    let tray = TrayFit { icons: cells.saturating_sub(2), hidden: true };
    lay_out_zones(look, size, [&[module(ModuleKind::StartButton)], &[], &end(cells)], &WindowListInput::default(), tray)
}

/// Every Wide look on a left or right bar.
pub(super) fn looks() -> Vec<BarSpec> {
    let mut looks = Vec::new();
    for edge in [DockEdge::Left, DockEdge::Right] {
        for form in FORMS {
            for style in STYLES {
                looks.push(spec(edge, form, style, 48.0, BarWidth::Wide));
            }
        }
    }
    looks
}

pub(super) fn tray_cells(layout: &BarLayout) -> Vec<&PlacedElement> {
    let tray = |element: &&PlacedElement| {
        matches!(element.kind, ModuleKind::TrayChevron | ModuleKind::TrayIcon(_) | ModuleKind::Indicator(_))
    };
    layout.elements.iter().filter(tray).collect()
}

fn of_kind(layout: &BarLayout, kind: ModuleKind) -> &PlacedElement {
    layout.elements.iter().find(|element| element.kind == kind).expect("placed")
}

/// Where the element column starts across the band.
fn column_left(look: &BarSpec) -> f32 {
    match (look.is_islands(), look.edge) {
        (false, _) => 8.0,
        (true, DockEdge::Left) => 10.0,
        (true, _) => 6.0,
    }
}

fn overlaps(first: LogicalRect, second: LogicalRect) -> bool {
    first.left < second.right - TOLERANCE
        && second.left < first.right - TOLERANCE
        && first.top < second.bottom - TOLERANCE
        && second.top < first.bottom - TOLERANCE
}

#[test]
fn the_cells_sit_in_rows_of_seven_plates_on_a_32_pitch_from_one_column_on_both_edges() {
    for look in looks() {
        for cells in COUNTS {
            let layout = lay(&look, 1080.0, cells);
            let tray = tray_cells(&layout);
            assert_eq!(tray.len(), cells, "{look:?}");
            let first = tray[0].visual;
            for (index, cell) in tray.iter().enumerate() {
                let visual = cell.visual;
                let at = format!("{look:?} {cells} cells, cell {index}");
                assert_eq!((visual.width(), visual.height()), (28.0, 28.0), "{at}");
                assert_eq!(visual.left - column_left(&look), 32.0 * (index % 7) as f32, "{at}");
                assert_eq!(visual.top - first.top, 28.0 * (index / 7) as f32, "{at}");
            }
            let last = tray[cells - 1].visual;
            assert_eq!(last.bottom - first.top, 28.0 * cells.div_ceil(7) as f32, "{look:?} {cells}: the group's length");
            let telemetry = of_kind(&layout, ModuleKind::Telemetry).visual;
            let clock = of_kind(&layout, ModuleKind::Clock).visual;
            assert_eq!(first.top - telemetry.bottom, 16.0, "{look:?} {cells}: the gap above");
            assert_eq!(clock.top - last.bottom, 16.0, "{look:?} {cells}: the gap below");
        }
    }
}

#[test]
fn an_eighth_cell_moves_the_end_zone_up_by_a_row() {
    for look in looks() {
        let top = |cells| of_kind(&lay(&look, 1080.0, cells), ModuleKind::Telemetry).visual.top;
        assert_eq!(top(7) - top(8), 28.0, "{look:?}");
        assert_eq!(top(14) - top(15), 28.0, "{look:?}");
        assert_eq!(top(5), top(7), "{look:?}: a part-filled row takes its whole row");
    }
}

#[test]
fn the_docked_console_plate_is_the_column_wide_and_reaches_4_past_the_rows() {
    for look in looks().into_iter().filter(|look| !look.is_islands() && look.is_console()) {
        for cells in COUNTS {
            let layout = lay(&look, 1080.0, cells);
            let tray = tray_cells(&layout);
            let plate = layout.containers[tray[0].container].bounds;
            assert_eq!(plate.width(), 224.0, "{look:?} {cells}");
            assert_eq!((plate.left, plate.right), (8.0, 232.0), "{look:?} {cells}");
            assert_eq!(plate.top, tray[0].visual.top - 4.0, "{look:?} {cells}");
            assert_eq!(plate.bottom, tray[cells - 1].visual.bottom + 4.0, "{look:?} {cells}");
            assert!(tray.iter().all(|cell| cell.container == tray[0].container), "{look:?}: one plate");
        }
    }
}

#[test]
fn hit_areas_are_disjoint_hold_their_plates_and_share_the_row_seams() {
    for look in looks() {
        for cells in COUNTS {
            let layout = lay(&look, 1080.0, cells);
            let tray = tray_cells(&layout);
            let hit = |index: usize| tray[index].hit.expect("answers the pointer");
            for (index, cell) in tray.iter().enumerate() {
                let at = format!("{look:?} {cells} cells, cell {index}");
                assert!(inside(cell.visual, hit(index)), "{at}: holds its plate");
                for other in &tray[index + 1..] {
                    assert!(!overlaps(hit(index), other.hit.expect("hit")), "{at}: disjoint");
                }
                let (column, row_cells) = (index % 7, (cells - index / 7 * 7).min(7));
                let x = cell.visual.left;
                assert_eq!(hit(index).left, if column == 0 { 0.0 } else { x - 2.0 }, "{at}: near side");
                let far = match (column + 1 < row_cells, row_cells == 7) {
                    (true, _) => x + 30.0,
                    (false, true) => BAND,
                    (false, false) => x + 32.0,
                };
                assert_eq!(hit(index).right, far, "{at}: far side");
                if index + 7 < cells {
                    assert_eq!(hit(index).bottom, hit(index + 7).top, "{at}: the seam");
                }
            }
            assert_eq!(hit(0).top, tray[0].visual.top - 8.0, "{look:?} {cells}: the top row reaches into the gap");
            assert_eq!(hit(cells - 1).bottom, tray[cells - 1].visual.bottom + 8.0, "{look:?} {cells}: the bottom row too");
        }
    }
}

#[test]
fn the_empty_remainder_of_a_part_filled_row_is_a_miss() {
    for look in looks() {
        for cells in COUNTS.into_iter().filter(|cells| cells % 7 != 0) {
            let layout = lay(&look, 1080.0, cells);
            let last = tray_cells(&layout)[cells - 1].visual;
            let point = LogicalPoint { x: last.left + 32.0 + 14.0, y: (last.top + last.bottom) / 2.0 };
            let hit = layout.elements.iter().find(|element| element.hit.is_some_and(|hit| hit.contains(point)));
            assert!(hit.is_none(), "{look:?} {cells}: {:?}", hit.map(|element| element.kind));
        }
    }
}

#[test]
fn a_fling_to_either_side_edge_lands_on_the_end_cell_of_the_row() {
    for look in looks() {
        let layout = lay(&look, 1080.0, 18);
        let tray = tray_cells(&layout);
        let at = |x: f32, row: usize| {
            let y = tray[row * 7].visual.top + 14.0;
            let found = layout.elements.iter().find(|element| element.hit.is_some_and(|hit| hit.contains(LogicalPoint { x, y })));
            tray.iter().position(|cell| Some(cell.path) == found.map(|element| element.path))
        };
        for row in 0..2 {
            assert_eq!(at(0.5, row), Some(row * 7), "{look:?}: the screen edge of a left bar, column 0");
            assert_eq!(at(BAND - 0.5, row), Some(row * 7 + 6), "{look:?}: the screen edge of a right bar, column 6");
        }
        assert_eq!(at(0.5, 2), Some(14), "{look:?}: the part-filled row's first cell");
    }
}
