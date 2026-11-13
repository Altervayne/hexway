//! The tray in the bar's layout: the chevron only while an icon is hidden or
//! folded, each icon a cell of the window list's size and gap on every edge,
//! form and thickness but the Wide grid, the group contiguous with Hexway's
//! indicators, every cell its own hit area, and the fit ladder folding icons
//! one at a time, the farthest from the clock first, after the media controls
//! go minimal and before the world clocks drop.

// -- Crate Imports --
use super::layout::{BarLayout, LayoutModule, TrayFit, lay_out_zones};
use super::layout_tests::{TOLERANCE, bar_size, every_spec, spec};
use super::spec::{BarSpec, ModuleKind, Orientation};
use super::window_list::WindowListInput;
use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
use crate::render::{DpiScale, LogicalSize};
use crate::ui::status::IndicatorKind;

fn module(kind: ModuleKind) -> LayoutModule {
    LayoutModule { kind, interactive: kind != ModuleKind::Telemetry }
}

/// The End zone of a Main bar with `icons` tray icons on it.
fn end(icons: u8) -> Vec<LayoutModule> {
    let mut end = vec![module(ModuleKind::Telemetry), module(ModuleKind::TrayChevron)];
    end.extend((0..icons).map(|slot| module(ModuleKind::TrayIcon(slot))));
    end.extend([
        module(ModuleKind::Indicator(IndicatorKind::Microphone)),
        module(ModuleKind::QuickSettings),
        module(ModuleKind::WorldClocks(1)),
        module(ModuleKind::Clock),
        module(ModuleKind::History),
        module(ModuleKind::Bell),
    ]);
    end
}

fn lay(look: &BarSpec, size: LogicalSize, icons: u8, hidden: bool) -> BarLayout {
    let start = [module(ModuleKind::StartButton)];
    let center = [module(ModuleKind::Media)];
    let tray = TrayFit { icons: usize::from(icons), hidden };
    lay_out_zones(look, size, [&start, &center, &end(icons)], &WindowListInput::default(), tray)
}

fn kinds(layout: &BarLayout) -> Vec<ModuleKind> {
    layout.elements.iter().map(|element| element.kind).collect()
}

/// A tray cell's length along the bar on `look`.
fn cell(look: &BarSpec) -> f32 {
    match (look.orientation(), look.is_islands(), look.density()) {
        (Orientation::Vertical, ..) => 28.0,
        (Orientation::Horizontal, _, super::spec::Density::Thin) => 24.0,
        (Orientation::Horizontal, true, _) => 28.0,
        (Orientation::Horizontal, false, super::spec::Density::Compact) => 28.0,
        (Orientation::Horizontal, false, super::spec::Density::Comfortable) => 32.0,
    }
}

#[test]
fn the_chevron_shows_only_while_an_icon_is_hidden() {
    let look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
    let size = bar_size(&look, 1920.0, 1080.0);
    let none_hidden = kinds(&lay(&look, size, 2, false));
    assert!(!none_hidden.contains(&ModuleKind::TrayChevron));
    assert!(none_hidden.contains(&ModuleKind::TrayIcon(0)) && none_hidden.contains(&ModuleKind::TrayIcon(1)));
    let hidden = kinds(&lay(&look, size, 2, true));
    let at = |kind| hidden.iter().position(|shown| *shown == kind).expect("shown");
    assert!(at(ModuleKind::TrayChevron) < at(ModuleKind::TrayIcon(0)), "the chevron leads the tray");
    assert!(at(ModuleKind::TrayIcon(1)) < at(ModuleKind::Indicator(IndicatorKind::Microphone)), "the indicators close it");
}

#[test]
fn windows_own_icons_that_are_off_bring_no_chevron() {
    use crate::tray::{PlaceFacts, arrange};
    let look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
    let size = bar_size(&look, 1920.0, 1080.0);
    let icon = |windows_duplicate, arrival| PlaceFacts { record: None, windows_duplicate, promoted: false, arrival, hidden_by_app: false };
    let laid = |facts: &[PlaceFacts]| {
        let arranged = arrange(facts);
        kinds(&lay(&look, size, arranged.bar.len() as u8, !arranged.hidden.is_empty()))
    };
    assert!(!laid(&[icon(true, 0), icon(true, 1)]).contains(&ModuleKind::TrayChevron), "only icons off");
    assert!(laid(&[icon(true, 0), icon(false, 1)]).contains(&ModuleKind::TrayChevron), "an app's icon is hidden behind it");
}

#[test]
fn every_cell_is_a_window_button_s_size_and_gap_and_its_own_hit_area_on_every_bar() {
    // A Wide bar lays its cells out as a grid, which has its own tests.
    for look in every_spec().into_iter().filter(|look| !look.is_wide()) {
        let size = bar_size(&look, 1920.0, 1080.0);
        let layout = lay(&look, size, 3, true);
        let horizontal = look.orientation() == Orientation::Horizontal;
        let tray: Vec<_> = layout
            .elements
            .iter()
            .filter(|element| matches!(element.kind, ModuleKind::TrayChevron | ModuleKind::TrayIcon(_) | ModuleKind::Indicator(_)))
            .collect();
        assert_eq!(tray.len(), 5, "{look:?}: the chevron, three icons and an indicator");
        let gap = if horizontal && !look.is_islands() { 4.0 } else { 0.0 };
        for pair in tray.windows(2) {
            let (main, end) = if horizontal {
                (pair[1].visual.left, pair[0].visual.right)
            } else {
                (pair[1].visual.top, pair[0].visual.bottom)
            };
            assert!((main - end - gap).abs() < TOLERANCE, "{look:?}: {:?} then {:?}", pair[0].kind, pair[1].kind);
        }
        for element in &tray {
            let length = if horizontal { element.visual.width() } else { element.visual.height() };
            assert!((length - cell(&look)).abs() < TOLERANCE, "{look:?}: {:?} is {length}", element.kind);
            assert!(element.hit.is_some(), "{look:?}: {:?} answers the pointer", element.kind);
        }
    }
}

/// The folds a Main bar of three icons goes through as it shortens.
fn folds(hidden: bool) -> Vec<usize> {
    let look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
    let mut seen = Vec::new();
    for width in (400..1400).rev().step_by(4) {
        let layout = lay(&look, LogicalSize { width: width as f32, height: 48.0 }, 3, hidden);
        let shown = kinds(&layout);
        let fold = layout.tray_fold;
        if seen.last() != Some(&fold) {
            seen.push(fold);
        }
        for slot in 0..3u8 {
            assert_eq!(shown.contains(&ModuleKind::TrayIcon(slot)), usize::from(slot) >= fold, "{width}: fold {fold}");
        }
        assert_eq!(shown.contains(&ModuleKind::TrayChevron), hidden || fold > 0, "{width}: the chevron holds them");
        if fold > 0 {
            assert!(!shown.contains(&ModuleKind::Telemetry), "{width}: telemetry went first");
            assert_eq!(layout.media_fit, super::MediaFit::Minimal, "{width}: media went minimal first");
        }
        if !shown.iter().any(|kind| matches!(kind, ModuleKind::WorldClocks(_))) {
            assert_eq!(fold, 3, "{width}: every icon folds before the world clocks drop");
        }
    }
    seen
}

#[test]
fn icons_fold_one_at_a_time_from_the_farthest_after_media_goes_minimal_and_before_world_clocks_drop() {
    assert_eq!(folds(true), [0, 1, 2, 3], "one icon at a time behind a chevron already there");
    assert_eq!(folds(false), [0, 2, 3], "a first fold brings the chevron, so it gains room only with a second");
}

#[test]
fn a_picture_is_asked_for_at_the_exact_device_size_of_every_scale() {
    let look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
    let mut bar = super::Bar::new(look, crate::locale::Catalog::english());
    let cell = crate::ui::bar::TrayCellShown { id: 1, picture: Some(9), ..Default::default() };
    bar.set_tray(crate::ui::bar::TrayShown { on_bar: vec![cell], hidden: Vec::new(), ink: 0xE8E6E2, drop_at: None });
    for (dpi, pixels) in [(96, 16), (120, 20), (144, 24), (168, 28), (192, 32), (216, 36), (240, 40)] {
        let wanted = bar.wanted_tray_pictures(DpiScale::from_dots_per_inch(dpi));
        assert_eq!(wanted.len(), 1);
        assert_eq!((wanted[0].0, wanted[0].1), (9, pixels), "{dpi} dpi");
        assert_eq!(wanted[0].2, crate::ui::bar::tray_picture_key(9, pixels, 0xE8E6E2));
    }
}
