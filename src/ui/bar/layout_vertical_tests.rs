//! The bar layout on left and right bars, and the cross-axis rules every bar
//! keeps: the slim and Wide status islands at their designed lengths, the Start
//! island's shape and inset, separators only between premium groups, and every
//! element centred across its container.

// -- Crate Imports --
use super::layout::{BarLayout, ContainerKind, IslandShape};
use super::layout_tests::{TOLERANCE, bar_size, every_spec, lay_out_default, spec};
use super::spec::{BarSpec, ModuleKind, Orientation};
use crate::config::{BarForm, BarStyle, BarWidth, Details, DockEdge};
use crate::render::LogicalRect;

fn left(form: BarForm, style: BarStyle, width: BarWidth) -> BarLayout {
    let spec = spec(DockEdge::Left, form, style, 48.0, width);
    lay_out_default(&spec, bar_size(&spec, 1920.0, 1080.0))
}

fn edges(rect: LogicalRect) -> (f32, f32, f32, f32) {
    (rect.left, rect.top, rect.right, rect.bottom)
}

/// The last island: the one holding the status groups.
fn status_island(layout: &BarLayout) -> LogicalRect {
    layout
        .containers
        .iter()
        .max_by(|first, second| first.bounds.bottom.total_cmp(&second.bounds.bottom))
        .expect("a status island")
        .bounds
}

#[test]
fn vertical_status_islands_take_their_designed_lengths() {
    let cases = [
        (
            BarStyle::Premium,
            BarWidth::Slim,
            (6.0, 922.0, 54.0, 1074.0),
        ),
        (
            BarStyle::Premium,
            BarWidth::Wide,
            (6.0, 930.0, 238.0, 1074.0),
        ),
        (
            BarStyle::Console,
            BarWidth::Slim,
            (6.0, 898.0, 54.0, 1074.0),
        ),
        (
            BarStyle::Console,
            BarWidth::Wide,
            (6.0, 906.0, 238.0, 1074.0),
        ),
    ];
    for (style, width, expected) in cases {
        let layout = left(BarForm::Islands, style, width);
        assert_eq!(
            edges(status_island(&layout)),
            expected,
            "{style:?} {width:?}"
        );
    }
}

#[test]
fn the_slim_start_island_is_a_tall_hexagon_or_a_round_square() {
    let layout = left(BarForm::Islands, BarStyle::Premium, BarWidth::Slim);
    assert_eq!(edges(layout.containers[0].bounds), (6.0, 6.0, 54.0, 70.0));
    assert_eq!(
        layout.containers[0].kind,
        ContainerKind::Island {
            shape: IslandShape::VerticalHexagon,
            textured: false
        }
    );
    assert_eq!(edges(layout.elements[0].visual), (8.0, 8.0, 52.0, 68.0));

    let mut plain = spec(
        DockEdge::Left,
        BarForm::Islands,
        BarStyle::Premium,
        48.0,
        BarWidth::Slim,
    );
    plain.details = Details::NONE;
    let layout = lay_out_default(&plain, bar_size(&plain, 1920.0, 1080.0));
    assert_eq!(edges(layout.containers[0].bounds), (6.0, 6.0, 54.0, 54.0));
    assert_eq!(
        layout.containers[0].kind,
        ContainerKind::Island {
            shape: IslandShape::Round,
            textured: false
        }
    );
}

#[test]
fn vertical_telemetry_and_clock_take_their_designed_lengths() {
    let docked = left(BarForm::Docked, BarStyle::Premium, BarWidth::Slim);
    let lengths: Vec<(ModuleKind, f32, f32)> = docked
        .elements
        .iter()
        .map(|element| (element.kind, element.visual.top, element.visual.bottom))
        .collect();
    assert_eq!(
        lengths,
        vec![
            (ModuleKind::StartButton, 8.0, 48.0),
            (ModuleKind::Telemetry, 928.0, 1004.0),
            (ModuleKind::Clock, 1020.0, 1072.0),
        ]
    );
    assert_eq!(docked.separators[0].center.y, 1012.0);
    assert_eq!(docked.separators[0].length, 24.0);
    let wide = left(BarForm::Docked, BarStyle::Premium, BarWidth::Wide);
    let telemetry = wide.elements[1].visual;
    assert_eq!(
        (telemetry.top, telemetry.bottom, telemetry.width()),
        (936.0, 992.0, 224.0)
    );
    assert_eq!(wide.separators[0].length, 192.0);
    let islands = left(BarForm::Islands, BarStyle::Premium, BarWidth::Slim);
    assert_eq!(islands.separators[0].center.y, 1010.0);
    assert_eq!(islands.separators[0].length, 32.0);
}

#[test]
fn only_premium_bars_draw_separators() {
    for spec in every_spec() {
        let layout = lay_out_default(&spec, bar_size(&spec, 1920.0, 1080.0));
        if spec.is_console() {
            assert!(layout.separators.is_empty(), "{spec:?}");
        } else {
            assert_eq!(layout.separators.len(), 1, "{spec:?}");
        }
    }
}

/// A rect's centre across a bar of `spec`.
fn cross_centre(spec: &BarSpec, rect: LogicalRect) -> f32 {
    match spec.orientation() {
        Orientation::Horizontal => (rect.top + rect.bottom) / 2.0,
        Orientation::Vertical => (rect.left + rect.right) / 2.0,
    }
}

#[test]
fn every_element_is_centred_across_its_container() {
    for spec in every_spec() {
        let layout = lay_out_default(&spec, bar_size(&spec, 1920.0, 1080.0));
        for element in &layout.elements {
            let container = layout.containers[element.container].bounds;
            let offset = cross_centre(&spec, element.visual) - cross_centre(&spec, container);
            assert!(offset.abs() < TOLERANCE, "{spec:?} {element:?}");
        }
    }
}
