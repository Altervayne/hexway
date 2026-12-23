//! The fit ladder on whole bars, every edge, form and width, from a wide
//! screen down to a short one: every layout is one of the ladder's steps,
//! a shorter bar never takes a step back, the Start button, the status
//! cluster and the clock always stay, nothing overlaps while the bar is not
//! on its last step, and the window list keeps its floor. Docked and
//! horizontal, the media controls in the middle sit centred while the list
//! fits and slide toward the End zone when it does not; on islands they are
//! their own island; on a vertical bar they pack against the End zone. On a
//! horizontal bar they give way form by form before a window folds into
//! "+N".

// -- Crate Imports --
use super::layout::{BarLayout, ContainerKind, LayoutModule, lay_out_zones};
use super::layout_tests::{TOLERANCE, bar_size, spec};
use super::media_fit::{LADDER, MediaFit, ladder};
use super::metrics::{GROUP_GAP, start_always_compact};
use super::spec::{BarSpec, ModuleKind};
use super::window_list::{FitMode, WindowListInput};
use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
use crate::render::LogicalRect;

fn module(kind: ModuleKind) -> LayoutModule {
    LayoutModule {
        kind,
        interactive: kind != ModuleKind::Telemetry,
    }
}

fn windows(count: u64) -> WindowListInput {
    WindowListInput {
        keys: (1..=count).collect(),
        children: vec![Vec::new(); count as usize],
        mode: Some(FitMode::Icons),
        hives: 0,
        dock: Vec::new(),
    }
}

/// Main's whole lineup: Start and the list, the media controls in the
/// centre, then telemetry, two world clocks, the cluster and the clock.
fn lay_out_main(spec: &BarSpec, screen: (f32, f32), list: &WindowListInput) -> BarLayout {
    let start = [module(ModuleKind::StartButton), module(ModuleKind::WindowList)];
    let center = [module(ModuleKind::Media)];
    let end = [
        module(ModuleKind::Telemetry),
        module(ModuleKind::WorldClocks(2)),
        module(ModuleKind::QuickSettings),
        module(ModuleKind::Clock),
    ];
    lay_out_zones(spec, bar_size(spec, screen.0, screen.1), [&start, &center, &end], list, Default::default())
}

fn find(layout: &BarLayout, kind: ModuleKind) -> Option<LogicalRect> {
    layout.elements.iter().find(|element| element.kind == kind).map(|element| element.visual)
}

/// The ladder step a layout shows, by its place in the ladder: the first
/// whose fixed modules match, with the media controls at its form or, given
/// way to the windows, a smaller one.
fn step_of(spec: &BarSpec, layout: &BarLayout) -> Option<usize> {
    let start = layout.elements.iter().find(|element| element.kind == ModuleKind::StartButton)?;
    let shown = (
        start.compact,
        find(layout, ModuleKind::Telemetry).is_none(),
        find(layout, ModuleKind::WorldClocks(2)).is_none(),
    );
    ladder(spec, start_always_compact(spec), 0).position(|step| {
        (step.compact, step.drop_telemetry, step.drop_world) == shown && step.media <= layout.media_fit
    })
}

fn overlap(first: LogicalRect, second: LogicalRect) -> bool {
    first.left < second.right - TOLERANCE
        && second.left < first.right - TOLERANCE
        && first.top < second.bottom - TOLERANCE
        && second.top < first.bottom - TOLERANCE
}

/// Along the bar: a rect's start and end.
fn along(spec: &BarSpec, rect: LogicalRect) -> (f32, f32) {
    if spec.edge.is_horizontal() { (rect.left, rect.right) } else { (rect.top, rect.bottom) }
}

#[test]
fn a_shorter_bar_gives_way_down_the_ladder_and_never_back() {
    for edge in [DockEdge::Bottom, DockEdge::Top, DockEdge::Left, DockEdge::Right] {
        for form in [BarForm::Docked, BarForm::Islands] {
            for width in [BarWidth::Slim, BarWidth::Wide] {
                let spec = spec(edge, form, BarStyle::Premium, 48.0, width);
                let mut last = 0;
                let mut reached = Vec::new();
                for screen in (0..=56).map(|step| 2560.0 - step as f32 * 40.0) {
                    let layout = lay_out_main(&spec, (screen, screen), &windows(6));
                    let step = step_of(&spec, &layout).unwrap_or_else(|| panic!("{spec:?} at {screen}: not a ladder step"));
                    assert!(step >= last, "{spec:?} at {screen}: back from step {last} to {step}");
                    last = step;
                    reached.push(step);
                    for kept in [ModuleKind::StartButton, ModuleKind::QuickSettings, ModuleKind::Clock] {
                        assert!(find(&layout, kept).is_some(), "{spec:?} at {screen}: {kept:?} left");
                    }
                    if step + 1 < LADDER.len() {
                        let buttons = layout.elements.iter().filter(|element| element.kind == ModuleKind::WindowList).count();
                        assert!(buttons >= 1, "{spec:?} at {screen}: the list lost its floor");
                        for (index, element) in layout.elements.iter().enumerate() {
                            for other in &layout.elements[index + 1..] {
                                assert!(
                                    !overlap(element.visual, other.visual),
                                    "{spec:?} at {screen}: {:?} over {:?}",
                                    element.kind,
                                    other.kind
                                );
                            }
                        }
                    }
                }
                assert_eq!(reached.first(), Some(&0), "{spec:?}: a wide screen gives nothing way");
                assert!(last > 0, "{spec:?}: a short screen gives way");
            }
        }
    }
}

#[test]
fn titles_off_never_shows_a_title_on_any_bar() {
    for edge in [DockEdge::Bottom, DockEdge::Left] {
        let mut untitled = spec(edge, BarForm::Docked, BarStyle::Console, 40.0, BarWidth::Wide);
        untitled.media_titles = false;
        for screen in [2560.0, 1280.0, 900.0] {
            let layout = lay_out_main(&untitled, (screen, screen), &windows(4));
            assert_ne!(layout.media_fit, MediaFit::Full, "{edge:?} at {screen}");
        }
    }
}

#[test]
fn docked_media_sits_centred_until_the_list_needs_room_then_slides_toward_the_end() {
    for edge in [DockEdge::Bottom, DockEdge::Top] {
        let spec = spec(edge, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
        let few = lay_out_main(&spec, (2560.0, 1440.0), &windows(3));
        let media = find(&few, ModuleKind::Media).expect("media shows");
        assert_eq!(few.media_fit, MediaFit::Full);
        let centre = (media.left + media.right) / 2.0;
        assert!((centre - 1280.0).abs() < TOLERANCE, "{edge:?}: centred at {centre}");
        let many = lay_out_main(&spec, (2560.0, 1440.0), &windows(40));
        let slid = find(&many, ModuleKind::Media).expect("media shows");
        assert!(slid.left > media.left + TOLERANCE, "{edge:?}: the media controls did not yield");
        let end = find(&many, ModuleKind::Telemetry).expect("telemetry stays");
        assert!(slid.right <= end.left - GROUP_GAP + TOLERANCE, "{edge:?}: the media controls ran into the end");
        let last_button = many
            .elements
            .iter()
            .filter(|element| element.kind == ModuleKind::WindowList)
            .map(|element| element.visual.right)
            .fold(0.0, f32::max);
        assert!(last_button <= slid.left - GROUP_GAP + TOLERANCE, "{edge:?}: the list runs under the media");
        let line = many.progress_line.expect("a horizontal bar has a progress line");
        assert_eq!((line.left, line.right), (slid.left, slid.right));
        let screen_side = if edge == DockEdge::Bottom { line.bottom == bar_size(&spec, 2560.0, 1440.0).height } else { line.top == 0.0 };
        assert!(screen_side, "{edge:?}: the progress line keeps to the screen edge");
    }
}

#[test]
fn island_media_is_an_island_and_vertical_media_packs_against_the_end() {
    let islands = spec(DockEdge::Bottom, BarForm::Islands, BarStyle::Console, 48.0, BarWidth::Slim);
    let layout = lay_out_main(&islands, (2560.0, 1440.0), &windows(3));
    let element = layout.elements.iter().find(|element| element.kind == ModuleKind::Media).expect("media shows");
    assert!(matches!(layout.containers[element.container].kind, ContainerKind::Island { .. }));
    let alone = layout.elements.iter().filter(|other| other.container == element.container).count();
    assert_eq!(alone, 1, "the media island holds the media controls alone");
    let line = layout.progress_line.expect("an island has its line inside");
    assert!(line.left > element.visual.left - 16.0 && line.right <= layout.containers[element.container].bounds.right);
    for width in [BarWidth::Slim, BarWidth::Wide] {
        let vertical = spec(DockEdge::Left, BarForm::Docked, BarStyle::Premium, 48.0, width);
        let layout = lay_out_main(&vertical, (1920.0, 1440.0), &windows(3));
        let media = find(&layout, ModuleKind::Media).expect("media shows");
        let telemetry = find(&layout, ModuleKind::Telemetry).expect("telemetry stays");
        let (_, media_end) = along(&vertical, media);
        let (telemetry_start, _) = along(&vertical, telemetry);
        assert!((telemetry_start - GROUP_GAP - media_end).abs() < TOLERANCE, "{width:?}");
        assert_eq!(layout.progress_line, None, "{width:?}: a vertical bar has no progress line");
    }
}

#[test]
fn every_set_of_cluster_icons_keeps_the_ladder_and_its_footprint() {
    use crate::config::{StatusIcon, StatusIcons};
    let sets: Vec<StatusIcons> = (1..8_u8)
        .map(|bits| {
            StatusIcon::ALL
                .into_iter()
                .enumerate()
                .filter(|(index, _)| bits & (1 << index) != 0)
                .fold(StatusIcons::NONE, |icons, (_, icon)| icons.with(icon))
        })
        .collect();
    for edge in [DockEdge::Bottom, DockEdge::Right] {
        for form in [BarForm::Docked, BarForm::Islands] {
            for width in [BarWidth::Slim, BarWidth::Wide] {
                for icons in &sets {
                    let mut spec = spec(edge, form, BarStyle::Console, 40.0, width);
                    spec.status_icons = *icons;
                    let mut last = 0;
                    for screen in (0..=24).map(|step| 2200.0 - step as f32 * 70.0) {
                        let layout = lay_out_main(&spec, (screen, screen), &windows(5));
                        let step = step_of(&spec, &layout).unwrap_or_else(|| panic!("{spec:?} at {screen}"));
                        assert!(step >= last, "{icons:?} {edge:?} {form:?} {width:?} at {screen}: back a step");
                        last = step;
                        let cluster = find(&layout, ModuleKind::QuickSettings).expect("the cluster never leaves");
                        let (start, end) = along(&spec, cluster);
                        let wanted = super::metrics::footprint(ModuleKind::QuickSettings, &spec, false).expect("a footprint");
                        assert!((end - start - wanted).abs() < TOLERANCE, "{icons:?} {edge:?} {width:?}: {}", end - start);
                    }
                }
            }
        }
    }
}
