//! The bar's red dot: it opens the status side on every edge, form, style
//! and width, the elements after it keeping their places and a bar with no
//! recording laid out as before; its hit meets its neighbour's; a click on it
//! stops the recording and its tip says so; and it breathes at full motion
//! and holds still at reduced motion and with animations off.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::layout::{BarLayout, ContainerKind, LayoutModule, PlacedElement, Zone, lay_out};
use super::layout_tests::{TOLERANCE, bar_size, every_spec, inside, spec};
use super::metrics::footprint;
use super::record_dot::{BREATH, DOT_LOW, HALO, HALO_PEAK, HALO_PERIOD};
use super::spec::{BarSpec, ModuleKind};
use super::window_list::WindowListInput;
use super::{Bar, PointerEvent};
use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LayerMotion, LogicalPoint, LogicalRect, MotionScale};
use crate::ui::hover_card::CardTarget;
use crate::ui::widget::WidgetAction;

/// The bar's own modules laid out on a 1920 x 1080 screen.
fn laid_out(bar: &Bar) -> BarLayout {
    let size = bar_size(&bar.spec, 1920.0, 1080.0);
    lay_out(&bar.spec, size, &bar.modules_for(Zone::Start), &bar.modules_for(Zone::End), &bar.window_list_input())
}

fn dot(layout: &BarLayout) -> PlacedElement {
    *layout.elements.iter().find(|element| element.kind == ModuleKind::RecordingDot).expect("the dot is laid out")
}

/// A rect's start and length along the bar, and its extent across.
fn along(spec: &BarSpec, rect: LogicalRect) -> (f32, f32, (f32, f32)) {
    if spec.edge.is_horizontal() {
        (rect.left, rect.width(), (rect.top, rect.bottom))
    } else {
        (rect.top, rect.height(), (rect.left, rect.right))
    }
}

fn centre(rect: LogicalRect) -> LogicalPoint {
    LogicalPoint { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 }
}

fn recording_bar(edge: DockEdge, form: BarForm, style: BarStyle, width: BarWidth) -> Bar {
    let mut bar = Bar::new(spec(edge, form, style, 48.0, width), Catalog::english());
    assert!(bar.set_recording(true));
    bar.layout = laid_out(&bar);
    bar
}

#[test]
fn a_bar_with_no_recording_lays_out_as_before_and_after_one_ended() {
    for look in every_spec() {
        let mut bar = Bar::new(look, Catalog::english());
        let before = laid_out(&bar);
        assert!(!bar.modules_for(Zone::End).iter().any(|module| module.kind == ModuleKind::RecordingDot));
        assert!(!bar.set_recording(false), "no change: {look:?}");
        assert!(bar.set_recording(true) && bar.set_recording(false));
        assert_eq!(laid_out(&bar), before, "{look:?}");
        assert!(bar.dot_scene(&Palette::CORRIDOR).is_empty(), "no layer: {look:?}");
    }
}

#[test]
fn the_dot_opens_the_status_side_on_every_edge_form_style_and_width_and_the_rest_keeps_its_place() {
    for look in every_spec() {
        let mut bar = Bar::new(look, Catalog::english());
        let before = laid_out(&bar);
        bar.set_recording(true);
        let after = laid_out(&bar);
        let end = bar.modules_for(Zone::End);
        assert_eq!(end[0], LayoutModule { kind: ModuleKind::RecordingDot, interactive: true }, "{look:?}");
        let dot = dot(&after);
        let (start, length, across) = along(&look, dot.visual);
        for element in before.elements.iter().filter(|element| element.path.zone == Zone::End) {
            let kept = after.elements.iter().find(|placed| placed.kind == element.kind).expect("still laid out");
            assert_eq!(kept.visual, element.visual, "{look:?} {:?} keeps its place", element.kind);
            assert!(along(&look, kept.visual).0 >= start + length, "{look:?}: the dot comes first");
        }
        assert!(inside(dot.visual, after.containers[dot.container].bounds), "{look:?}");
        for other in after.elements.iter().filter(|element| element.kind != ModuleKind::RecordingDot) {
            let apart = dot.visual.right <= other.visual.left + TOLERANCE
                || other.visual.right <= dot.visual.left + TOLERANCE
                || dot.visual.bottom <= other.visual.top + TOLERANCE
                || other.visual.bottom <= dot.visual.top + TOLERANCE;
            assert!(apart, "{look:?}: the dot overlaps {:?}", other.kind);
        }
        if look.is_wide() {
            assert_eq!((dot.visual.width(), dot.visual.height()), (28.0, 28.0), "a grid cell: {look:?}");
        } else {
            let cell = footprint(ModuleKind::TrayChevron, &look, false).expect("a tray cell");
            let clock = after.elements.iter().find(|element| element.kind == ModuleKind::Clock).expect("a clock");
            assert_eq!(length, cell, "a tray cell's length: {look:?}");
            assert_eq!(across, along(&look, clock.visual).2, "the clock's extent across: {look:?}");
        }
        let hit = dot.hit.expect("the dot answers the pointer");
        assert!(inside(dot.visual, hit), "{look:?}");
        if !look.is_wide() {
            let size = bar_size(&look, 1920.0, 1080.0);
            let band = if look.edge.is_horizontal() { size.height } else { size.width };
            assert_eq!(along(&look, hit).2, (0.0, band), "full thickness: {look:?}");
        }
        for other in after.elements.iter().filter(|element| element.kind != ModuleKind::RecordingDot) {
            if let Some(other_hit) = other.hit {
                assert!(!overlaps(hit, other_hit), "{look:?}: the dot's hit overlaps {:?}", other.kind);
            }
        }
        if look.is_console() && look.is_islands() && look.edge.is_horizontal() {
            let alone = after.elements.iter().filter(|element| element.container == dot.container).count();
            assert_eq!(alone, 1, "an island of its own: {look:?}");
            let telemetry = after.elements.iter().find(|element| element.kind == ModuleKind::Telemetry).expect("telemetry");
            let textured = after.containers[telemetry.container].kind;
            assert!(matches!(textured, ContainerKind::Island { textured: true, .. }), "{look:?}");
        }
    }
}

fn overlaps(first: LogicalRect, second: LogicalRect) -> bool {
    first.left < second.right - TOLERANCE
        && second.left < first.right - TOLERANCE
        && first.top < second.bottom - TOLERANCE
        && second.top < first.bottom - TOLERANCE
}

#[test]
fn the_dot_s_hit_meets_its_neighbour_s_with_no_gap_and_no_overlap() {
    let module = |kind| LayoutModule { kind, interactive: true };
    let start = [module(ModuleKind::StartButton)];
    let end = [module(ModuleKind::RecordingDot), module(ModuleKind::Telemetry), module(ModuleKind::Clock)];
    for look in every_spec() {
        let size = bar_size(&look, 1920.0, 1080.0);
        let layout = lay_out(&look, size, &start, &end, &WindowListInput::default());
        let hit_of = |kind| layout.elements.iter().find(|element| element.kind == kind).and_then(|element| element.hit);
        let (dot, next) = (hit_of(ModuleKind::RecordingDot).expect("a hit"), hit_of(ModuleKind::Telemetry).expect("a hit"));
        let (dot_start, dot_length, _) = along(&look, dot);
        let dot_end = dot_start + dot_length;
        let next_start = along(&look, next).0;
        // Islands of their own leave the wide gap between them a miss.
        let own_islands = look.is_console() && look.is_islands() && look.edge.is_horizontal();
        if own_islands {
            assert!(dot_end < next_start, "{look:?}");
        } else {
            assert!((dot_end - next_start).abs() < TOLERANCE, "{look:?}: {dot_end} then {next_start}");
        }
    }
}

#[test]
fn on_console_islands_the_dot_keeps_an_island_of_its_own_whatever_follows_it() {
    let module = |kind| LayoutModule { kind, interactive: kind != ModuleKind::Telemetry };
    let start = [module(ModuleKind::StartButton)];
    let dot_kind = module(ModuleKind::RecordingDot);
    for edge in [DockEdge::Bottom, DockEdge::Top] {
        let look = spec(edge, BarForm::Islands, BarStyle::Console, 48.0, BarWidth::Slim);
        let size = bar_size(&look, 1920.0, 1080.0);
        for (follows, textured) in [(ModuleKind::Telemetry, true), (ModuleKind::Clock, false)] {
            let layout = lay_out(&look, size, &start, &[dot_kind, module(follows)], &WindowListInput::default());
            let dot = dot(&layout);
            let next = layout.elements.iter().find(|element| element.kind == follows).expect("laid out");
            assert_ne!(dot.container, next.container, "{edge:?} {follows:?}: two islands");
            assert_eq!(layout.elements.iter().filter(|element| element.container == dot.container).count(), 1);
            let ContainerKind::Island { textured: dot_texture, .. } = layout.containers[dot.container].kind else { panic!("an island") };
            let ContainerKind::Island { textured: next_texture, .. } = layout.containers[next.container].kind else { panic!("an island") };
            assert_eq!((dot_texture, next_texture), (false, textured), "{edge:?} {follows:?}: telemetry keeps its texture");
        }
    }
}

#[test]
fn a_click_on_the_dot_stops_the_recording_and_its_tip_says_so_until_it_goes() {
    for edge in [DockEdge::Bottom, DockEdge::Left] {
        for width in [BarWidth::Slim, BarWidth::Wide] {
            let mut bar = recording_bar(edge, BarForm::Docked, BarStyle::Premium, width);
            let dot = dot(&bar.layout);
            let at = centre(dot.visual);
            bar.on_mouse(PointerEvent::Pressed { position: at });
            let outcome = bar.on_mouse(PointerEvent::Released { position: at });
            assert_eq!(outcome.action, WidgetAction::StopRecording, "{edge:?} {width:?}");
            assert_eq!(bar.hovered_card(), Some((CardTarget::RecordingDot, dot.visual)));
            let tip = bar.card_content(CardTarget::RecordingDot).expect("a tip");
            assert_eq!((tip.title, tip.lines), (None, vec!["Recording. Click to stop.".to_owned()]));
            assert!(bar.set_recording(false));
            assert_eq!(bar.interaction.hovered, None, "the hover is let go as the End zone moves");
            assert_eq!(bar.card_content(CardTarget::RecordingDot), None, "the tip goes with the dot");
        }
    }
}

#[test]
fn the_dot_breathes_at_full_motion_and_holds_still_at_reduced_motion_and_with_animations_off() {
    let palette = Palette::CORRIDOR;
    for style in [BarStyle::Premium, BarStyle::Console] {
        let bar = recording_bar(DockEdge::Bottom, BarForm::Docked, style, BarWidth::Slim);
        let middle = centre(dot(&bar.layout).visual);
        bar.follow_motion(MotionScale::Full);
        let layers = bar.dot_scene(&palette);
        assert_eq!(layers.len(), 2, "the halo, then the dot");
        let (halo, dot) = (layers[0], layers[1]);
        assert_eq!(centre(halo.bounds), middle);
        assert_eq!(centre(dot.bounds), middle);
        assert!(halo.bounds.width() > HALO && halo.bounds.width() < HALO + 4.0);
        assert_eq!((halo.opacity, dot.opacity), (0.0, 1.0), "the halo rests unseen, the dot at full");
        let LayerMotion::Pulse { peak, cycles, period, generation } = dot.motion else { panic!("the dot breathes") };
        assert_eq!((peak, period, cycles), (DOT_LOW, BREATH, u32::MAX));
        assert_eq!(BREATH, Duration::from_millis(1600));
        let LayerMotion::Pulse { peak: halo_peak, period: halo_period, generation: halo_generation, .. } = halo.motion else {
            panic!("the halo breathes")
        };
        assert_eq!((halo_peak, halo_period, halo_generation), (HALO_PEAK, HALO_PERIOD, generation), "in step");
        for motion in [MotionScale::Reduced, MotionScale::Off] {
            bar.follow_motion(motion);
            let layers = bar.dot_scene(&palette);
            assert_eq!(layers.len(), 1, "no halo: {motion:?}");
            assert_eq!((layers[0].motion, layers[0].opacity), (LayerMotion::None, 1.0), "the dot holds still: {motion:?}");
            assert_eq!(centre(layers[0].bounds), middle);
        }
    }
}

#[test]
fn a_new_recording_breathes_anew() {
    let mut bar = recording_bar(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, BarWidth::Slim);
    let generation = |bar: &Bar| match bar.dot_scene(&Palette::CORRIDOR)[1].motion {
        LayerMotion::Pulse { generation, .. } => generation,
        _ => panic!("the dot breathes"),
    };
    let first = generation(&bar);
    bar.set_recording(false);
    bar.set_recording(true);
    bar.layout = laid_out(&bar);
    assert_ne!(generation(&bar), first);
}
