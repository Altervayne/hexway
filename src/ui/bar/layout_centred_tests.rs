//! The centred group across every form, style and density, at 1920 and 1366
//! and at 1920 and 2560 seen at 125 to 175 percent, with no media, the media
//! at the left and at the bar's end, icons and adaptive buttons, hives or
//! none: every edge of the group on the 4 DIP grid, an unclamped group on the
//! bar's centre within 2 DIP, the group inside its run, nothing overlapping,
//! "+N" only once the media are minimal, and how many buttons a 1920 and a
//! 1366 bar keep centred, and keep before "+N".

// -- Crate Imports --
use super::layout::{BarLayout, LayoutModule, TrayFit, lay_out_zones};
use super::layout_tests::{FORMS, STYLES, THICKNESSES, TOLERANCE, bar_size, spec};
use super::media_fit::MediaFit;
use super::spec::{BarSpec, ModuleKind};
use super::window_list::{FitMode, OVERFLOW_KEY, WindowListInput};
use crate::config::{BarAlignment, BarForm, BarStyle, BarWidth, CentredMediaPlace, DockEdge, StartButtonSearch};

/// 1920 and 1366 at 100 percent, 1920 at 125, 150 and 175, 2560 at 175.
const LENGTHS: [f32; 6] = [1920.0, 1366.0, 1536.0, 1280.0, 1920.0 / 1.75, 2560.0 / 1.75];
const SCALES: [f32; 7] = [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5];

fn module(kind: ModuleKind) -> LayoutModule {
    LayoutModule { kind, interactive: kind != ModuleKind::Telemetry }
}

/// A bar's whole lineup: Start and the list, the media controls when they
/// show, and the default bar's end: telemetry, the tray's chevron and three
/// icons, the cluster, the clock, History and the bell.
pub(super) fn lay_out_lineup(spec: &BarSpec, length: f32, list: &WindowListInput, media: bool) -> BarLayout {
    let start = [module(ModuleKind::StartButton), module(ModuleKind::WindowList)];
    let center: Vec<LayoutModule> = if media { vec![module(ModuleKind::Media)] } else { Vec::new() };
    let end = [
        module(ModuleKind::Telemetry),
        module(ModuleKind::TrayChevron),
        module(ModuleKind::TrayIcon(0)),
        module(ModuleKind::TrayIcon(1)),
        module(ModuleKind::TrayIcon(2)),
        module(ModuleKind::QuickSettings),
        module(ModuleKind::Clock),
        module(ModuleKind::History),
        module(ModuleKind::Bell),
    ];
    let tray = TrayFit { icons: 3, hidden: true };
    lay_out_zones(spec, bar_size(spec, length, 1080.0), [&start, &center, &end], list, tray)
}

pub(super) fn windows(count: u64, mode: FitMode, hives: usize) -> WindowListInput {
    WindowListInput { keys: (1..=count).collect(), children: vec![Vec::new(); count as usize], mode: Some(mode), hives, dock: Vec::new() }
}

pub(super) fn centred(form: BarForm, style: BarStyle, thickness: f32) -> BarSpec {
    BarSpec { alignment: BarAlignment::Centred, ..spec(DockEdge::Bottom, form, style, thickness, BarWidth::Slim) }
}

/// A centred bar with the search field off: its group heads with the logo
/// alone.
pub(super) fn centred_logo(form: BarForm, style: BarStyle, thickness: f32) -> BarSpec {
    BarSpec { start_search: StartButtonSearch::Off, ..centred(form, style, thickness) }
}

pub(super) fn overflows(layout: &BarLayout) -> bool {
    layout.elements.iter().any(|element| element.kind == ModuleKind::WindowList && element.path.item == OVERFLOW_KEY)
}

/// The group's edges along the bar: Start and each button, and the islands
/// or plates holding them.
fn group_edges(layout: &BarLayout) -> Vec<f32> {
    let mut edges = Vec::new();
    for element in &layout.elements {
        if !matches!(element.kind, ModuleKind::StartButton | ModuleKind::WindowList) {
            continue;
        }
        let container = layout.containers[element.container];
        if element.container != 0 || !matches!(container.kind, super::layout::ContainerKind::Strip) {
            edges.extend([container.bounds.left, container.bounds.right]);
        }
        let islands_start = element.kind == ModuleKind::StartButton && matches!(container.kind, super::layout::ContainerKind::Island { .. });
        if !islands_start {
            edges.extend([element.visual.left, element.visual.right]);
        }
    }
    edges
}

fn on_grid(value: f32) -> bool {
    (value / 4.0 - (value / 4.0).round()).abs() < 1e-3
}

/// Every layout the sweep checks, with what it was laid out for.
fn sweep() -> Vec<(BarLayout, String)> {
    let mut all = Vec::new();
    for form in FORMS {
        for style in STYLES {
            for thickness in THICKNESSES {
                for length in LENGTHS {
                    for (media, place) in [(false, CentredMediaPlace::Left), (true, CentredMediaPlace::Left), (true, CentredMediaPlace::BarEnd)] {
                        for mode in [FitMode::Icons, FitMode::Adaptive] {
                            for count in (0..=40).filter(|count| mode == FitMode::Icons || count % 4 == 0) {
                                let hives = if count >= 6 && count % 5 == 1 { 2 } else { 0 };
                                let spec = BarSpec { centred_media_place: place, ..centred(form, style, thickness) };
                                let layout = lay_out_lineup(&spec, length, &windows(count, mode, hives), media);
                                all.push((layout, format!("{form:?} {style:?} {thickness} {length} {media} {place:?} {mode:?} n{count}")));
                            }
                        }
                    }
                }
            }
        }
    }
    all
}

#[test]
fn every_edge_of_the_group_lands_on_the_grid_and_whole_pixels_at_every_scale() {
    for (layout, label) in sweep() {
        for edge in group_edges(&layout) {
            assert!(on_grid(edge), "{label}: edge {edge}");
            for scale in SCALES {
                assert!((edge * scale - (edge * scale).round()).abs() < 1e-3, "{label}: {edge} at {scale}");
            }
        }
    }
}

#[test]
fn an_unclamped_group_sits_on_the_bar_s_centre_and_every_group_stays_in_its_run() {
    for (layout, label) in sweep() {
        let group = layout.group.unwrap_or_else(|| panic!("{label}: a centred bar places its group"));
        let length = layout.show_desktop.map_or(0.0, |sliver| sliver.right);
        if !group.clamped {
            let centre = group.start + group.length / 2.0;
            assert!((centre - length / 2.0).abs() <= 2.0 + TOLERANCE, "{label}: off by {}", centre - length / 2.0);
        }
        assert!(group.start >= group.run.start - TOLERANCE, "{label}: before its run");
        assert!(group.start + group.length <= group.run.end + TOLERANCE, "{label}: past its run");
    }
}

#[test]
fn nothing_overlaps_and_plus_n_comes_only_once_the_media_are_minimal() {
    for (layout, label) in sweep() {
        let mut spans: Vec<(f32, f32)> = layout.elements.iter().map(|element| (element.visual.left, element.visual.right)).collect();
        spans.sort_by(|first, second| first.0.total_cmp(&second.0));
        for pair in spans.windows(2) {
            assert!(pair[1].0 >= pair[0].1 - TOLERANCE, "{label}: {pair:?}");
        }
        let media = layout.elements.iter().any(|element| element.kind == ModuleKind::Media);
        if overflows(&layout) && media {
            assert_eq!(layout.media_fit, MediaFit::Minimal, "{label}");
        }
    }
}

/// How many icon buttons stay centred from one up, and the most before
/// "+N", on a 48 bar `length` long whose Start has its field `search`.
fn thresholds(form: BarForm, length: f32, media: bool, search: StartButtonSearch) -> (u64, u64) {
    let (mut symmetric, mut before_overflow) = (0, 0);
    let spec = BarSpec { start_search: search, ..centred(form, BarStyle::Premium, 48.0) };
    for count in 1..=45 {
        let layout = lay_out_lineup(&spec, length, &windows(count, FitMode::Icons, 0), media);
        if layout.group.is_some_and(|group| !group.clamped) && symmetric == count - 1 {
            symmetric = count;
        }
        if !overflows(&layout) {
            before_overflow = count;
        }
    }
    (symmetric, before_overflow)
}

#[test]
fn the_group_stays_centred_up_to_15_icons_on_1920_and_2_on_1366_with_the_field_or_without() {
    // The field gives way before the group would leave the centre or a
    // window fold into "+N", so it never costs a window either.
    for search in [StartButtonSearch::WhenRoom, StartButtonSearch::Off] {
        assert_eq!(thresholds(BarForm::Docked, 1920.0, false, search), (15, 28), "{search:?}");
        assert_eq!(thresholds(BarForm::Docked, 1920.0, true, search), (15, 26), "{search:?}");
        assert_eq!(thresholds(BarForm::Islands, 1920.0, false, search), (16, 31), "{search:?}");
        assert_eq!(thresholds(BarForm::Islands, 1920.0, true, search), (16, 29), "{search:?}");
        assert_eq!(thresholds(BarForm::Docked, 1366.0, false, search), (2, 15), "{search:?}");
        assert_eq!(thresholds(BarForm::Docked, 1366.0, true, search), (2, 13), "{search:?}");
        assert_eq!(thresholds(BarForm::Islands, 1366.0, false, search).0, thresholds(BarForm::Islands, 1366.0, false, StartButtonSearch::Off).0);
    }
}

#[test]
fn no_window_folds_into_plus_n_while_the_field_shows_on_any_bar() {
    for (edge, alignment) in [(DockEdge::Bottom, BarAlignment::Left), (DockEdge::Bottom, BarAlignment::Centred), (DockEdge::Left, BarAlignment::Left)] {
        for form in FORMS {
            for style in STYLES {
                for width in [BarWidth::Slim, BarWidth::Wide] {
                    let spec = BarSpec { alignment, ..spec(edge, form, style, 48.0, width) };
                    for (length, media) in [(1920.0, false), (1920.0, true), (1366.0, true), (1080.0, false)] {
                        for count in 1..=45 {
                            let layout = lay_out_lineup(&spec, length, &windows(count, FitMode::Icons, 0), media);
                            let start = layout.elements.iter().find(|element| element.kind == ModuleKind::StartButton).expect("Start");
                            let label = format!("{edge:?} {alignment:?} {form:?} {style:?} {width:?} {length} {media} n{count}");
                            assert!(start.compact || !overflows(&layout), "{label}: +N beside the field");
                            let clamped = layout.group.is_some_and(|group| group.clamped);
                            assert!(start.compact || !clamped, "{label}: off-centre beside the field");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_media_give_way_full_then_untitled_then_minimal_before_plus_n() {
    let (mut full, mut untitled, mut minimal) = (0, 0, 0);
    for count in 1..=40 {
        let layout = lay_out_lineup(&centred(BarForm::Docked, BarStyle::Premium, 48.0), 1920.0, &windows(count, FitMode::Icons, 0), true);
        if overflows(&layout) {
            continue;
        }
        match layout.media_fit {
            MediaFit::Full => full = count,
            MediaFit::Untitled => untitled = count,
            MediaFit::Minimal => minimal = count,
        }
    }
    assert_eq!((full, untitled, minimal), (21, 25, 26));
}

#[test]
fn each_new_icon_moves_a_centred_group_half_a_pitch_on_the_grid() {
    for form in FORMS {
        for thickness in THICKNESSES {
            let spec = centred(form, BarStyle::Premium, thickness);
            let mut previous: Option<BarLayout> = None;
            // Up to 10 icons the Start field stays; from the 11th on it gives way and the group re-centres.
            for count in 1..=10 {
                let layout = lay_out_lineup(&spec, 1920.0, &windows(count, FitMode::Icons, 0), false);
                let button = layout.elements.iter().find(|element| element.kind == ModuleKind::WindowList).expect("a button");
                let pitch = button.visual.right - button.visual.left + if form == BarForm::Docked { 4.0 } else { 0.0 };
                if let (Some(before), Some(now)) = (previous.as_ref().and_then(|layout| layout.group), layout.group) {
                    if !before.clamped && !now.clamped {
                        let step = before.start - now.start;
                        assert!(on_grid(step) && (step - pitch / 2.0).abs() <= 2.0, "{form:?} {thickness} n{count}: {step}");
                    }
                }
                previous = Some(layout);
            }
        }
    }
}

#[test]
fn the_end_zone_starts_where_the_default_bar_s_end_begins_today() {
    let left = |form| BarSpec { alignment: BarAlignment::Left, ..centred(form, BarStyle::Premium, 48.0) };
    let docked = lay_out_lineup(&left(BarForm::Docked), 1920.0, &windows(0, FitMode::Icons, 0), false);
    let telemetry = docked.elements.iter().find(|element| element.kind == ModuleKind::Telemetry).expect("telemetry");
    assert_eq!(telemetry.visual.left, 1332.0);
    let islands = lay_out_lineup(&left(BarForm::Islands), 1920.0, &windows(0, FitMode::Icons, 0), false);
    let status = islands.containers.last().expect("the status island");
    assert_eq!(status.bounds.left, 1330.0);
}
