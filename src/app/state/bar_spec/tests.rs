//! What each change to a bar's spec costs, the cluster's icons a machine
//! shows, and the surface each form draws on.

// -- Crate Imports --
use super::{BarChange, BarSpec, classify_bar_change, shown_icons};
use super::super::bar_reservation::band_on;
use crate::config::{
    BarAlignment, BarForm, BarLineup, BarModule, BarModules, BarPart, BarStyle, BarWidth, CentredMediaPlace, Details,
    DockEdge, MediaPlace, StatusIcon, StatusIcons, WindowScope,
};
use crate::platform::{ScreenRectangle, window_over};
use crate::render::{DpiScale, SurfaceOpacity};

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

#[test]
fn a_top_bar_beside_a_dock_reserves_one_pixel_less_than_it_draws_at_every_scale() {
    let screen = ScreenRectangle { left: -1920, top: 0, right: 0, bottom: 1080 };
    for dpi in [96, 120, 144, 168, 192, 240] {
        let drawn = DpiScale::from_dots_per_inch(dpi).logical_to_physical(32.0);
        let top_bar = BarSpec { part: BarPart::TopBar, ..spec(DockEdge::Top, BarForm::Docked, 32.0) };
        let (band, overhang) = band_on(&top_bar, screen, dpi);
        assert_eq!((band.height(), overhang), (drawn - 1, 1), "{dpi}: reserved");
        assert_eq!(window_over(top_bar.edge, band, overhang), ScreenRectangle { bottom: drawn, ..screen }, "{dpi}: drawn");
        for form in [BarForm::Docked, BarForm::Islands] {
            let whole = spec(DockEdge::Top, form, 32.0);
            let (band, past) = band_on(&whole, screen, dpi);
            assert_eq!((band.height(), past), (drawn, 0), "{dpi} {form:?}: any other bar keeps its band");
        }
    }
    // The notch stands over the drawn bar, so its ground is as deep.
    let notch = include_str!("../shelf/stand.rs");
    assert!(notch.contains("(bar.handle, bar.dpi, bar.handle.screen_bounds())"));
}
