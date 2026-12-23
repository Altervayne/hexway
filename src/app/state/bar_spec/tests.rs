//! What each change to a bar's spec costs, the cluster's icons a machine
//! shows, and the surface each form draws on.

// -- Crate Imports --
use super::{BarChange, BarSpec, classify_bar_change, shown_icons};
use crate::config::{
    BarAlignment, BarForm, BarLineup, BarModule, BarModules, BarPart, BarStyle, BarWidth, CentredMediaPlace, Details,
    DockEdge, MediaPlace, StatusIcon, StatusIcons, WindowScope,
};
use crate::render::SurfaceOpacity;

fn spec(edge: DockEdge, form: BarForm, band: f32) -> BarSpec {
    BarSpec {
        part: BarPart::Whole,
        edge,
        form,
        style: BarStyle::Premium,
        details: Details::ALL,
        thickness_logical_pixels: if edge.is_horizontal() { band } else { 48.0 },
        width: BarWidth::Slim,
        clock_seconds: false,
        band_thickness_logical: band,
        lineup: BarLineup::home(BarModules::of(&BarModule::ALL)),
        window_scope: WindowScope::ThisScreen,
        is_main: true,
        media_titles: true,
        status_icons: StatusIcons::ALL,
        alignment: BarAlignment::Left,
        media_place: MediaPlace::BarEnd,
        centred_media_place: CentredMediaPlace::Left,
        start_search: crate::config::StartButtonSearch::WhenRoom,
        show_desktop: true,
    }
}

#[test]
fn every_switch_costs_what_its_row_says() {
    let docked = spec(DockEdge::Bottom, BarForm::Docked, 48.0);
    let cases = [
        // Nothing.
        (docked, (false, None, false)),
        // Form at the same density: a surface swap, no reflow.
        (
            spec(DockEdge::Bottom, BarForm::Islands, 48.0),
            (false, Some(SurfaceOpacity::Translucent), true),
        ),
        // Density: one reflow, and a new layout.
        (
            spec(DockEdge::Bottom, BarForm::Docked, 40.0),
            (true, None, true),
        ),
        // Aesthetic: a repaint only.
        (
            BarSpec {
                style: BarStyle::Console,
                ..docked
            },
            (false, None, true),
        ),
        // Alignment: a new layout on the same band.
        (
            BarSpec {
                alignment: BarAlignment::Centred,
                ..docked
            },
            (false, None, true),
        ),
        // Edge: one reflow on the same registration, and a new orientation.
        (
            spec(DockEdge::Left, BarForm::Docked, 56.0),
            (true, None, true),
        ),
        (
            spec(DockEdge::Top, BarForm::Docked, 48.0),
            (true, None, true),
        ),
    ];
    for (new, (redock, opacity, restyle)) in cases {
        assert_eq!(
            classify_bar_change(docked, new),
            BarChange {
                redock,
                opacity,
                restyle
            },
            "{new:?}"
        );
    }
    assert!(!classify_bar_change(docked, docked).is_any());
}

#[test]
fn the_cluster_drops_a_battery_the_machine_lacks_and_is_never_empty() {
    let volume = StatusIcons::NONE.with(StatusIcon::Volume);
    assert_eq!(shown_icons(StatusIcons::ALL, true), StatusIcons::ALL);
    assert_eq!(shown_icons(StatusIcons::ALL, false), StatusIcons::ALL.without(StatusIcon::Battery));
    let battery = StatusIcons::NONE.with(StatusIcon::Battery);
    assert_eq!(shown_icons(battery, true), battery);
    assert_eq!(shown_icons(battery, false), volume, "a desktop keeps the volume");
    assert_eq!(shown_icons(StatusIcons::NONE, true), volume);
    let docked = spec(DockEdge::Bottom, BarForm::Docked, 48.0);
    let fewer = BarSpec { status_icons: volume, ..docked };
    assert!(classify_bar_change(docked, fewer).restyle, "fewer icons lay the bar out again");
}

#[test]
fn a_form_sets_its_surface_opacity() {
    assert_eq!(
        spec(DockEdge::Top, BarForm::Docked, 48.0).opacity(),
        SurfaceOpacity::Opaque
    );
    assert_eq!(
        spec(DockEdge::Top, BarForm::Islands, 48.0).opacity(),
        SurfaceOpacity::Translucent
    );
}
