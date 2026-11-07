//! The tray grid under the pointer: the freeze over the grid's box (every
//! cell kind's rows, the remainder included), what apps change waiting for
//! the pointer while the person's own drop lands at once, and the plate each
//! kind of cell takes on console islands.

// -- Crate Imports --
use super::layout::{LayoutModule, TrayFit, lay_out_zones};
use super::layout_grid_tests::{lay, tray_cells};
use super::layout_tests::{bar_size, spec};
use super::spec::ModuleKind;
use super::window_list::WindowListInput;
use super::{Bar, PointerEvent, TrayCellShown, TrayShown};
use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
use crate::render::theme::Palette;
use crate::render::{LogicalPoint, LogicalRect, Shape};
use crate::ui::status::IndicatorKind;

fn shown(ids: &[u64], drop_at: Option<usize>) -> TrayShown {
    let cell = |id: &u64| TrayCellShown { id: *id, picture: Some(*id), ..TrayCellShown::default() };
    TrayShown { on_bar: ids.iter().map(cell).collect(), hidden: vec![cell(&99)], ink: 0, drop_at }
}

fn centre(rect: LogicalRect) -> LogicalPoint {
    LogicalPoint { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 }
}

/// A Wide left bar whose tray is the chevron, six icons and two indicators:
/// a full row of tray cells, then a row of indicators only.
fn bar_with_two_rows() -> Bar {
    let look = spec(DockEdge::Left, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Wide);
    let mut bar = Bar::new(look, crate::locale::Catalog::english());
    bar.set_tray(shown(&[1, 2, 3, 4, 5, 6], None));
    let module = |kind| LayoutModule { kind, interactive: kind != ModuleKind::Telemetry };
    let mut end = vec![module(ModuleKind::Telemetry), module(ModuleKind::TrayChevron)];
    end.extend((0..6).map(|slot| module(ModuleKind::TrayIcon(slot))));
    end.extend([IndicatorKind::Microphone, IndicatorKind::Camera].map(|kind| module(ModuleKind::Indicator(kind))));
    end.push(module(ModuleKind::Clock));
    let zones: [&[LayoutModule]; 3] = [&[module(ModuleKind::StartButton)], &[], &end];
    let tray = TrayFit { icons: 6, hidden: true };
    bar.layout = lay_out_zones(&look, bar_size(&look, 1920.0, 1080.0), zones, &WindowListInput::default(), tray);
    bar
}

#[test]
fn the_grid_s_box_holds_every_cell_kind_and_the_remainder_of_an_indicator_row() {
    let bar = bar_with_two_rows();
    let cells = tray_cells(&bar.layout);
    assert_eq!(cells.len(), 9);
    let indicator = cells[7].visual;
    assert!(bar.over_tray_grid(centre(indicator)), "on an indicator");
    let remainder = LogicalPoint { x: indicator.right + 64.0, y: centre(indicator).y };
    assert!(bar.over_tray_grid(remainder), "the remainder of the indicator row");
    assert!(bar.over_tray_grid(centre(cells[0].visual)), "the first row");
    assert!(!bar.over_tray_grid(LogicalPoint { x: remainder.x, y: cells[0].visual.top - 4.0 }), "above the rows");
    assert!(!bar.over_tray_grid(LogicalPoint { x: remainder.x, y: indicator.bottom + 4.0 }), "below the rows");
}

#[test]
fn the_pointer_in_the_remainder_holds_an_app_s_change_until_it_leaves() {
    let mut bar = bar_with_two_rows();
    let remainder = {
        let indicator = tray_cells(&bar.layout)[8].visual;
        LogicalPoint { x: indicator.right + 64.0, y: centre(indicator).y }
    };
    bar.on_mouse(PointerEvent::Moved { position: remainder });
    assert!(bar.interaction.in_tray_grid);
    assert!(!bar.set_tray(shown(&[6, 5, 4, 3, 2, 1], None)), "an app's change waits");
    assert!(bar.status.pending_tray.is_some());
    bar.on_mouse(PointerEvent::Exited);
    assert!(bar.status.pending_tray.is_none(), "and lands as the pointer leaves");
    let order: Vec<u64> = bar.tray_shown().on_bar.iter().map(|cell| cell.id).collect();
    assert_eq!(order, [6, 5, 4, 3, 2, 1]);
}

#[test]
fn the_person_s_own_drop_lands_at_once_and_the_marker_never_waits() {
    let mut bar = bar_with_two_rows();
    bar.interaction.in_tray_grid = true;
    assert!(bar.set_tray(shown(&[1, 2, 3, 4, 5, 6], Some(2))), "the marker shows while the pointer is in the box");
    assert!(bar.set_tray(shown(&[1, 2, 3, 4, 5, 6], None)), "and clears");
    assert!(!bar.set_tray(shown(&[2, 1, 3, 4, 5, 6], None)), "an app's reorder waits");
    bar.release_tray_hold(true);
    assert!(bar.set_tray(shown(&[3, 2, 1, 4, 5, 6], None)), "the drop lands");
    assert!(bar.status.pending_tray.is_none());
    bar.release_tray_hold(false);
    assert!(!bar.set_tray(shown(&[1, 2, 3, 4, 5, 6], None)), "apps wait again");
}

#[test]
fn only_a_wide_bar_has_a_tray_grid() {
    for (edge, width, grid) in [
        (DockEdge::Left, BarWidth::Wide, true),
        (DockEdge::Right, BarWidth::Wide, true),
        (DockEdge::Left, BarWidth::Slim, false),
        (DockEdge::Bottom, BarWidth::Wide, false),
    ] {
        let look = spec(edge, BarForm::Docked, BarStyle::Premium, 48.0, width);
        assert_eq!(look.has_tray_grid(), grid, "{edge:?} {width:?}");
    }
}

/// The plate under the hovered element of `kind` on a console island bar.
fn plate(edge: DockEdge, width: BarWidth, kind: ModuleKind) -> Shape {
    let look = spec(edge, BarForm::Islands, BarStyle::Console, 48.0, width);
    let mut bar = Bar::new(look, crate::locale::Catalog::english());
    bar.layout = lay(&look, 1080.0, 5);
    bar.bar_size = bar_size(&look, 1920.0, 1080.0);
    let element = *bar.layout.elements.iter().find(|element| element.kind == kind).expect("placed");
    bar.interaction.hovered = Some(element.path);
    bar.hovered_plate(&Palette::CORRIDOR).expect("a plate").0
}

#[test]
fn a_wide_console_island_cell_takes_the_chamfer_and_the_others_keep_their_hexagon() {
    for edge in [DockEdge::Left, DockEdge::Right] {
        for kind in [ModuleKind::TrayChevron, ModuleKind::TrayIcon(0), ModuleKind::Indicator(IndicatorKind::Microphone)] {
            let shape = plate(edge, BarWidth::Wide, kind);
            assert!(matches!(shape, Shape::Chamfer { cut, .. } if cut == 4.0), "{edge:?} {kind:?}: {shape:?}");
        }
        let clock = plate(edge, BarWidth::Wide, ModuleKind::Clock);
        assert!(matches!(clock, Shape::Hexagon { .. }), "{edge:?}: a Wide clock {clock:?}");
        let slim = plate(edge, BarWidth::Slim, ModuleKind::TrayChevron);
        assert!(matches!(slim, Shape::Hexagon { .. }), "{edge:?}: a slim cell {slim:?}");
    }
}
