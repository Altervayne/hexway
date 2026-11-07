//! The tray grid beside the rest of the bar: every plate on whole device
//! pixels at every scale, the fit ladder folding only what empties a row, the
//! pointer's freeze over the grid's box, and Wide console islands' telemetry
//! standing as far from the island as it does on premium.

// -- Crate Imports --
use super::layout::{LayoutModule, TrayFit, lay_out_zones};
use super::layout_grid_tests::{lay, looks, tray_cells};
use super::layout_tests::{bar_size, lay_out_default, spec};
use super::media_fit::MediaFit;
use super::spec::ModuleKind;
use super::window_list::WindowListInput;
use super::{Bar, TrayCellShown, TrayHit, TrayShown};
use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
use crate::render::{DpiScale, LogicalPoint, LogicalSize};
use crate::ui::status::IndicatorKind;
use crate::ui::widgets::{telemetry_cells, wide_row_parts};

/// 100, 125, 150, 175, 200, 225 and 250 percent.
const SCALES: [u32; 7] = [96, 120, 144, 168, 192, 216, 240];
/// Float noise allowed on a device-pixel comparison.
const PIXEL_NOISE: f32 = 0.01;

#[test]
fn every_plate_snaps_to_whole_device_pixels_and_keeps_its_pitch_at_every_scale() {
    for look in looks() {
        let layout = lay(&look, 1080.0, 18);
        let tray = tray_cells(&layout);
        for dpi in SCALES {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let factor = dpi as f32 / 96.0;
            let snapped: Vec<_> = tray.iter().map(|cell| scale.snap_rect(cell.visual)).collect();
            for (index, plate) in snapped.iter().enumerate() {
                let at = format!("{look:?} {dpi} dpi, cell {index}");
                assert!((plate.width() * factor - 28.0 * factor).abs() < PIXEL_NOISE, "{at}: width");
                assert!((plate.height() * factor - 28.0 * factor).abs() < PIXEL_NOISE, "{at}: height");
                if index % 7 > 0 {
                    let pitch = (plate.left - snapped[index - 1].left) * factor;
                    assert!((pitch - 32.0 * factor).abs() < PIXEL_NOISE, "{at}: pitch {pitch}");
                }
                if index >= 7 {
                    let row = (plate.top - snapped[index - 7].top) * factor;
                    assert!((row - 28.0 * factor).abs() < PIXEL_NOISE, "{at}: row {row}");
                }
            }
        }
    }
}

/// The folds a Wide docked bar of 15 icons and 2 indicators goes through as
/// it shortens, with the cell count at each.
fn folds() -> Vec<(usize, usize)> {
    let look = spec(DockEdge::Left, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Wide);
    let module = |kind| LayoutModule { kind, interactive: kind != ModuleKind::Telemetry };
    let mut end = vec![module(ModuleKind::Telemetry), module(ModuleKind::TrayChevron)];
    end.extend((0..15).map(|slot| module(ModuleKind::TrayIcon(slot))));
    end.extend([IndicatorKind::Microphone, IndicatorKind::Camera].map(|kind| module(ModuleKind::Indicator(kind))));
    end.push(module(ModuleKind::Clock));
    let tray = TrayFit { icons: 15, hidden: false };
    let mut seen: Vec<(usize, usize)> = Vec::new();
    for height in (100..1100).rev().step_by(2) {
        let size = LogicalSize { width: 240.0, height: height as f32 };
        let zones: [&[_]; 3] = [&[module(ModuleKind::StartButton)], &[module(ModuleKind::Media)], &end];
        let layout = lay_out_zones(&look, size, zones, &WindowListInput::default(), tray);
        let (fold, cells) = (layout.tray_fold, tray_cells(&layout).len());
        if seen.last().map(|last| last.0) != Some(fold) {
            seen.push((fold, cells));
        }
        if fold > 0 {
            let shown: Vec<ModuleKind> = layout.elements.iter().map(|element| element.kind).collect();
            assert!(!shown.contains(&ModuleKind::Telemetry), "{height}: telemetry went first");
            assert_eq!(layout.media_fit, MediaFit::Minimal, "{height}: media went minimal first");
        }
    }
    seen
}

#[test]
fn only_a_fold_that_empties_a_row_lands() {
    let seen = folds();
    assert_eq!(seen, [(0, 17), (4, 14), (11, 7), (15, 3)], "the chevron counts as a cell");
    for pair in seen.windows(2) {
        let rows = |cells: usize| cells.div_ceil(7);
        assert!(rows(pair[1].1) < rows(pair[0].1) || pair[1].0 == 15, "{pair:?}: a fold that kept its rows landed");
    }
}

fn shown(ids: &[u64], hidden: bool) -> TrayShown {
    let cell = |id: &u64| TrayCellShown { id: *id, picture: Some(*id), ..TrayCellShown::default() };
    TrayShown {
        on_bar: ids.iter().map(cell).collect(),
        hidden: if hidden { vec![cell(&99)] } else { Vec::new() },
        ink: 0,
        drop_at: None,
    }
}

#[test]
fn the_grid_s_box_freezes_the_cells_and_its_remainder_answers_nothing() {
    let look = spec(DockEdge::Right, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Wide);
    let mut bar = Bar::new(look, crate::locale::Catalog::english());
    let ids: Vec<u64> = (1..=7).collect();
    bar.set_tray(shown(&ids, true));
    bar.layout = lay(&look, 1080.0, 9);
    let cells = tray_cells(&bar.layout);
    let (first, last) = (cells[0].visual, cells[8].visual);
    let centre = |rect: crate::render::LogicalRect| LogicalPoint { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 };
    assert_eq!(bar.tray_at(centre(first)), Some(TrayHit::Chevron));
    assert_eq!(bar.tray_at(centre(cells[1].visual)), Some(TrayHit::Icon(1)));
    let remainder = LogicalPoint { x: last.right + 32.0, y: centre(last).y };
    assert_eq!(bar.tray_at(remainder), None, "the empty part of the last row");
    assert!(bar.over_tray_grid(remainder) && bar.over_tray_grid(centre(first)));
    assert!(!bar.over_tray_grid(LogicalPoint { x: remainder.x, y: first.top - 4.0 }), "above the rows");
    assert!(!bar.over_tray_grid(LogicalPoint { x: remainder.x, y: last.bottom + 4.0 }), "below the rows");
    bar.interaction.in_tray_grid = true;
    let reversed: Vec<u64> = ids.iter().rev().copied().collect();
    assert!(!bar.set_tray(shown(&reversed, true)), "a reorder waits while the pointer is in the box");
    assert!(bar.status.pending_tray.is_some());
    bar.interaction.in_tray_grid = false;
    assert!(bar.land_pending_tray(), "and lands once it leaves");
}

#[test]
fn wide_console_island_telemetry_stands_as_far_from_the_island_as_on_premium() {
    for style in [BarStyle::Console, BarStyle::Premium] {
        for edge in [DockEdge::Left, DockEdge::Right] {
            let look = spec(edge, BarForm::Islands, style, 48.0, BarWidth::Wide);
            let layout = lay_out_default(&look, bar_size(&look, 1920.0, 1080.0));
            let telemetry = layout.elements.iter().find(|element| element.kind == ModuleKind::Telemetry).expect("telemetry");
            let island = layout.containers[telemetry.container].bounds;
            let at = format!("{look:?}");
            assert_eq!(telemetry.visual.left - island.left, 4.0, "{at}: 4 inside the island");
            assert_eq!(island.right - telemetry.visual.right, 4.0, "{at}: both sides");
            for row in telemetry_cells(&look, telemetry.visual) {
                let parts = wide_row_parts(row);
                assert_eq!(parts.label.left - island.left, 12.0, "{at}: the label");
                assert_eq!(island.right - parts.value.right, 12.0, "{at}: the value");
            }
        }
    }
}

#[test]
fn a_horizontal_console_island_still_stretches_its_telemetry() {
    let look = spec(DockEdge::Bottom, BarForm::Islands, BarStyle::Console, 48.0, BarWidth::Slim);
    let layout = lay_out_default(&look, bar_size(&look, 1920.0, 1080.0));
    let telemetry = layout.elements.iter().find(|element| element.kind == ModuleKind::Telemetry).expect("telemetry");
    let island = layout.containers[telemetry.container].bounds;
    assert_eq!((telemetry.visual.top - island.top, island.bottom - telemetry.visual.bottom), (2.0, 2.0));
}
