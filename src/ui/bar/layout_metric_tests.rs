//! The bar layout's pinned numbers on top and bottom bars: where the Corridor
//! bar lands, island padding and margins at every density, the console's own
//! telemetry island and its gap, the thin docked clock, the Start island's
//! inset, and thicknesses off the designed bands.

// -- Crate Imports --
use super::layout::{BarLayout, ContainerKind, IslandShape};
use super::layout_tests::{bar_size, lay_out_default, spec};
use super::spec::{BarSpec, ModuleKind};
use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
use crate::render::{LogicalRect, LogicalSize};

fn bottom(form: BarForm, style: BarStyle, thickness: f32) -> (BarSpec, BarLayout) {
    let spec = spec(DockEdge::Bottom, form, style, thickness, BarWidth::Slim);
    let layout = lay_out_default(&spec, bar_size(&spec, 1920.0, 1080.0));
    (spec, layout)
}

fn edges(rect: LogicalRect) -> (f32, f32, f32, f32) {
    (rect.left, rect.top, rect.right, rect.bottom)
}

fn container_edges(layout: &BarLayout) -> Vec<(f32, f32, f32, f32)> {
    layout
        .containers
        .iter()
        .map(|container| edges(container.bounds))
        .collect()
}

#[test]
fn the_corridor_bar_lands_where_the_design_draws_it() {
    let docked = spec(
        DockEdge::Bottom,
        BarForm::Docked,
        BarStyle::Premium,
        48.0,
        BarWidth::Slim,
    );
    let layout = lay_out_default(&docked, bar_size(&docked, 1920.0, 1080.0));
    let spans: Vec<(f32, f32)> = layout
        .elements
        .iter()
        .map(|element| (element.visual.left, element.visual.right))
        .collect();
    assert_eq!(
        spans,
        vec![(8.0, 228.0), (1660.0, 1816.0), (1832.0, 1912.0)]
    );
    assert_eq!(layout.separators.len(), 1);
    assert_eq!(layout.separators[0].center.x, 1824.0);
    assert_eq!(layout.elements[0].visual.top, 4.0);

    let islands = spec(
        DockEdge::Bottom,
        BarForm::Islands,
        BarStyle::Premium,
        48.0,
        BarWidth::Slim,
    );
    let layout = lay_out_default(&islands, bar_size(&islands, 1920.0, 1080.0));
    let islands_found: Vec<(f32, f32, f32, f32)> = layout
        .containers
        .iter()
        .map(|container| {
            let bounds = container.bounds;
            (bounds.left, bounds.right, bounds.top, bounds.bottom)
        })
        .collect();
    assert_eq!(
        islands_found,
        vec![(6.0, 242.0, 2.0, 42.0), (1614.0, 1914.0, 2.0, 42.0)]
    );
    assert_eq!(
        layout.containers[0].kind,
        ContainerKind::Island {
            shape: IslandShape::Hexagon,
            textured: false
        }
    );
}

#[test]
fn console_islands_give_telemetry_its_own_textured_island() {
    let console = spec(
        DockEdge::Bottom,
        BarForm::Islands,
        BarStyle::Console,
        48.0,
        BarWidth::Slim,
    );
    let layout = lay_out_default(&console, bar_size(&console, 1920.0, 1080.0));
    let widths: Vec<(f32, bool)> = layout
        .containers
        .iter()
        .map(|container| {
            let textured = matches!(container.kind, ContainerKind::Island { textured: true, .. });
            (container.bounds.width(), textured)
        })
        .collect();
    assert_eq!(widths, vec![(236.0, false), (180.0, false), (208.0, true)]);
}

#[test]
fn a_short_bar_collapses_the_field_then_drops_telemetry() {
    let docked = spec(
        DockEdge::Bottom,
        BarForm::Docked,
        BarStyle::Premium,
        48.0,
        BarWidth::Slim,
    );
    let roomy = lay_out_default(
        &docked,
        LogicalSize {
            width: 819.0,
            height: 48.0,
        },
    );
    assert!(!roomy.elements[0].compact);
    let tight = lay_out_default(
        &docked,
        LogicalSize {
            width: 420.0,
            height: 48.0,
        },
    );
    assert!(tight.elements[0].compact);
    assert_eq!(tight.elements.len(), 3);
    let cramped = lay_out_default(
        &docked,
        LogicalSize {
            width: 200.0,
            height: 48.0,
        },
    );
    let kinds: Vec<ModuleKind> = cramped
        .elements
        .iter()
        .map(|element| element.kind)
        .collect();
    assert_eq!(kinds, vec![ModuleKind::StartButton, ModuleKind::Clock]);
}

#[test]
fn extra_thickness_centres_the_designed_band() {
    let thick = spec(
        DockEdge::Bottom,
        BarForm::Docked,
        BarStyle::Premium,
        56.0,
        BarWidth::Slim,
    );
    let layout = lay_out_default(&thick, bar_size(&thick, 1920.0, 1080.0));
    assert_eq!(layout.elements[0].visual.top, 8.0);
    assert_eq!(layout.elements[0].visual.bottom, 48.0);
}

#[test]
fn premium_islands_pad_and_inset_by_density() {
    let (_, comfortable) = bottom(BarForm::Islands, BarStyle::Premium, 48.0);
    assert_eq!(
        edges(comfortable.elements[0].visual),
        (8.0, 4.0, 240.0, 40.0)
    );
    assert_eq!(comfortable.separators[0].center.x, 1782.0);
    assert_eq!(comfortable.separators[0].center.y, 22.0);
    let spans: Vec<(f32, f32)> = comfortable
        .elements
        .iter()
        .map(|element| (element.visual.left, element.visual.right))
        .collect();
    assert_eq!(
        spans,
        vec![(8.0, 240.0), (1618.0, 1774.0), (1790.0, 1910.0)]
    );

    let (_, compact) = bottom(BarForm::Islands, BarStyle::Premium, 40.0);
    assert_eq!(
        container_edges(&compact),
        vec![(4.0, 4.0, 240.0, 36.0), (1616.0, 4.0, 1916.0, 36.0)]
    );
    let (_, thin) = bottom(BarForm::Islands, BarStyle::Premium, 32.0);
    assert_eq!(
        container_edges(&thin),
        vec![(2.0, 2.0, 238.0, 30.0), (1618.0, 2.0, 1918.0, 30.0)]
    );
}

#[test]
fn console_islands_keep_an_island_gap_between_telemetry_and_status() {
    let (_, layout) = bottom(BarForm::Islands, BarStyle::Console, 48.0);
    assert_eq!(layout.containers[1].bounds.left, 1734.0);
    assert_eq!(layout.containers[2].bounds.right, 1726.0);
    let (_, compact) = bottom(BarForm::Islands, BarStyle::Console, 40.0);
    assert_eq!(compact.containers[1].bounds.left, 1736.0);
    assert_eq!(
        edges(compact.containers[2].bounds),
        (1476.0, 4.0, 1728.0, 36.0)
    );
}

#[test]
fn the_thin_docked_clock_is_narrower_and_one_row_console_telemetry_wider() {
    let (_, thin) = bottom(BarForm::Docked, BarStyle::Premium, 32.0);
    let clock = thin
        .elements
        .iter()
        .find(|element| element.kind == ModuleKind::Clock)
        .expect("a clock");
    assert_eq!((clock.visual.left, clock.visual.right), (1848.0, 1912.0));
    let (_, console) = bottom(BarForm::Docked, BarStyle::Console, 40.0);
    let telemetry = console
        .elements
        .iter()
        .find(|element| element.kind == ModuleKind::Telemetry)
        .expect("telemetry");
    assert_eq!(telemetry.visual.width(), 220.0);
}

#[test]
fn a_round_start_island_without_the_hexagon_detail() {
    let mut premium = spec(
        DockEdge::Bottom,
        BarForm::Islands,
        BarStyle::Premium,
        48.0,
        BarWidth::Slim,
    );
    premium.details = crate::config::Details::NONE;
    let layout = lay_out_default(&premium, bar_size(&premium, 1920.0, 1080.0));
    assert_eq!(
        layout.containers[0].kind,
        ContainerKind::Island {
            shape: IslandShape::Round,
            textured: false
        }
    );
    let console = BarSpec {
        aesthetic: BarStyle::Console,
        ..premium
    };
    let layout = lay_out_default(&console, bar_size(&console, 1920.0, 1080.0));
    assert_eq!(
        layout.containers[0].kind,
        ContainerKind::Island {
            shape: IslandShape::Hexagon,
            textured: false
        }
    );
}

#[test]
fn a_band_off_the_designed_thickness_centres_the_design_and_clips_evenly() {
    for form in [BarForm::Docked, BarForm::Islands] {
        let thin = spec(
            DockEdge::Bottom,
            form,
            BarStyle::Premium,
            24.0,
            BarWidth::Slim,
        );
        let layout = lay_out_default(
            &thin,
            LogicalSize {
                width: 1920.0,
                height: 24.0,
            },
        );
        for element in &layout.elements {
            let middle = (element.visual.top + element.visual.bottom) / 2.0;
            assert_eq!(middle, 12.0, "{form:?} {element:?}");
        }
    }
    let thick = spec(
        DockEdge::Bottom,
        BarForm::Islands,
        BarStyle::Premium,
        56.0,
        BarWidth::Slim,
    );
    let layout = lay_out_default(
        &thick,
        LogicalSize {
            width: 1920.0,
            height: 56.0,
        },
    );
    assert_eq!(
        (
            layout.containers[0].bounds.top,
            layout.containers[0].bounds.bottom
        ),
        (6.0, 46.0)
    );
}
