//! The bar's status side in its layout: the Show desktop sliver holds the
//! far end's margin on every form, edge and size, apart from every hit area,
//! lights under the pointer, and gives its room to the hits when it is off;
//! the clock is a button; and the world clocks stand before the clock and
//! are the last to leave a short bar, after the Start field and telemetry.

// -- Crate Imports --
use super::layout::{LayoutModule, lay_out};
use super::layout_tests::{TOLERANCE, bar_size, every_spec, spec};
use super::spec::ModuleKind;
use super::window_list::WindowListInput;
use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
use crate::render::LogicalSize;

fn module(kind: ModuleKind) -> LayoutModule {
    LayoutModule {
        kind,
        interactive: kind != ModuleKind::Telemetry,
    }
}

#[test]
fn the_far_corner_is_the_show_desktop_sliver_on_every_bar() {
    let start = [module(ModuleKind::StartButton)];
    let end = [module(ModuleKind::Telemetry), module(ModuleKind::Clock)];
    for spec in every_spec() {
        let size = bar_size(&spec, 1920.0, 1080.0);
        let layout = lay_out(&spec, size, &start, &end, &WindowListInput::default());
        let sliver = layout.show_desktop.expect("a sliver");
        let horizontal = spec.edge.is_horizontal();
        let (far, across) = if horizontal {
            (sliver.right, sliver.height())
        } else {
            (sliver.bottom, sliver.width())
        };
        let (length, band) = if horizontal {
            (size.width, size.height)
        } else {
            (size.height, size.width)
        };
        assert!((far - length).abs() < TOLERANCE, "{spec:?}");
        assert!((across - band).abs() < TOLERANCE, "{spec:?}");
        for element in &layout.elements {
            if let Some(hit) = element.hit {
                let clear = if horizontal {
                    hit.right <= sliver.left + TOLERANCE
                } else {
                    hit.bottom <= sliver.top + TOLERANCE
                };
                assert!(clear, "{spec:?}: {:?} reaches the sliver", element.kind);
            }
        }
        let clock = layout.elements.iter().find(|element| element.kind == ModuleKind::Clock);
        assert!(clock.is_some_and(|clock| clock.hit.is_some()), "{spec:?}: the clock is a button");
    }
}

#[test]
fn with_the_button_off_there_is_no_sliver_and_the_last_hit_reaches_the_far_end() {
    let start = [module(ModuleKind::StartButton)];
    let end = [module(ModuleKind::Clock)];
    for spec in every_spec() {
        let spec = super::spec::BarSpec { show_desktop: false, ..spec };
        let size = bar_size(&spec, 1920.0, 1080.0);
        let layout = lay_out(&spec, size, &start, &end, &WindowListInput::default());
        assert_eq!(layout.show_desktop, None, "{spec:?}");
        let clock = layout.elements.iter().find(|element| element.kind == ModuleKind::Clock);
        let hit = clock.and_then(|clock| clock.hit).expect("the clock is a button");
        let (far, length) = if spec.edge.is_horizontal() { (hit.right, size.width) } else { (hit.bottom, size.height) };
        assert!((far - length).abs() < TOLERANCE, "{spec:?}");
    }
}

#[test]
fn the_sliver_lights_under_the_pointer_and_darkens_while_pressed() {
    use super::Bar;
    use super::pointer::PointerEvent;
    use crate::render::{LogicalPoint, LogicalRect};
    let look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
    let mut bar = Bar::new(look, crate::locale::Catalog::english());
    bar.layout.show_desktop = Some(LogicalRect { left: 1912.0, top: 0.0, right: 1920.0, bottom: 48.0 });
    let at = |x: f32| LogicalPoint { x, y: 24.0 };
    assert!(bar.on_mouse(PointerEvent::Moved { position: at(1916.0) }).needs_redraw, "the hover fill shows");
    assert!(bar.interaction.sliver_hovered);
    assert!(!bar.on_mouse(PointerEvent::Moved { position: at(1915.0) }).needs_redraw, "still on it: no repaint");
    assert!(bar.on_mouse(PointerEvent::Pressed { position: at(1915.0) }).needs_redraw, "the pressed fill shows");
    assert!(bar.on_mouse(PointerEvent::Released { position: at(1915.0) }).needs_redraw, "back to the hover fill");
    assert!(bar.on_mouse(PointerEvent::Exited).needs_redraw, "the fill goes with the pointer");
    assert!(!bar.interaction.sliver_hovered);
    bar.on_mouse(PointerEvent::Pressed { position: at(1915.0) });
    bar.on_mouse(PointerEvent::Exited);
    assert!(!bar.interaction.sliver_pressed, "a press that left the bar is dropped");
    bar.on_mouse(PointerEvent::Moved { position: at(1915.0) });
    assert!(!bar.interaction.sliver_pressed, "no stale pressed tone on the way back");
}

#[test]
fn an_islands_bar_draws_no_sliver_tones_so_its_corner_never_repaints() {
    use super::Bar;
    use super::pointer::PointerEvent;
    use crate::render::{LogicalPoint, LogicalRect};
    let look = spec(DockEdge::Bottom, BarForm::Islands, BarStyle::Premium, 48.0, BarWidth::Slim);
    let mut bar = Bar::new(look, crate::locale::Catalog::english());
    bar.layout.show_desktop = Some(LogicalRect { left: 1912.0, top: 0.0, right: 1920.0, bottom: 48.0 });
    let at = |x: f32| LogicalPoint { x, y: 24.0 };
    assert!(!bar.on_mouse(PointerEvent::Moved { position: at(1916.0) }).needs_redraw);
    assert!(!bar.interaction.sliver_hovered);
    assert!(!bar.on_mouse(PointerEvent::Pressed { position: at(1916.0) }).needs_redraw);
    let released = bar.on_mouse(PointerEvent::Released { position: at(1916.0) });
    assert!(!released.needs_redraw);
    assert_eq!(released.action, crate::ui::widget::WidgetAction::RunQuickAction(crate::ui::widget::QuickAction::ShowDesktop));
}

#[test]
fn world_clocks_stand_before_the_clock_and_leave_a_short_bar_last() {
    let look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
    let start = [module(ModuleKind::StartButton)];
    let end = [
        module(ModuleKind::Telemetry),
        module(ModuleKind::WorldClocks(2)),
        module(ModuleKind::Clock),
    ];
    let shown = |width: f32| {
        let size = LogicalSize {
            width,
            height: 48.0,
        };
        let layout = lay_out(&look, size, &start, &end, &WindowListInput::default());
        let kinds: Vec<ModuleKind> = layout.elements.iter().map(|element| element.kind).collect();
        let world = layout
            .elements
            .iter()
            .find(|element| matches!(element.kind, ModuleKind::WorldClocks(_)))
            .map(|element| element.visual);
        let clock = layout
            .elements
            .iter()
            .find(|element| element.kind == ModuleKind::Clock)
            .map(|element| element.visual);
        if let (Some(world), Some(clock)) = (world, clock) {
            assert!(world.right <= clock.left + TOLERANCE, "world clocks before the clock");
            assert_eq!(world.width(), 128.0, "two clocks of 64");
        }
        kinds
    };
    let wide = shown(1920.0);
    assert!(wide.contains(&ModuleKind::Telemetry) && wide.contains(&ModuleKind::WorldClocks(2)));
    // 8 + 220 + 16 + 156 + 16 + 128 + 80 + 8 = 632: a shorter bar compacts
    // the Start field, then drops telemetry, then the world clocks.
    let no_telemetry = shown(330.0);
    assert!(!no_telemetry.contains(&ModuleKind::Telemetry));
    assert!(no_telemetry.contains(&ModuleKind::WorldClocks(2)));
    let narrowest = shown(200.0);
    assert!(!narrowest.contains(&ModuleKind::WorldClocks(2)));
    assert!(narrowest.contains(&ModuleKind::Clock) && narrowest.contains(&ModuleKind::StartButton));
}

#[test]
fn a_click_on_the_sliver_shows_the_desktop_and_a_slide_off_it_does_nothing() {
    use super::Bar;
    use super::pointer::PointerEvent;
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::ui::widget::{QuickAction, WidgetAction};
    let look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
    let mut bar = Bar::new(look, crate::locale::Catalog::english());
    bar.layout.show_desktop = Some(LogicalRect {
        left: 1912.0,
        top: 0.0,
        right: 1920.0,
        bottom: 48.0,
    });
    let at = |x: f32| LogicalPoint { x, y: 24.0 };
    let pressed = bar.on_mouse(PointerEvent::Pressed { position: at(1916.0) });
    assert!(pressed.pressed, "a press on the sliver closes what a press on a bar closes");
    let released = bar.on_mouse(PointerEvent::Released { position: at(1915.0) });
    assert_eq!(released.action, WidgetAction::RunQuickAction(QuickAction::ShowDesktop));
    bar.on_mouse(PointerEvent::Pressed { position: at(1916.0) });
    let away = bar.on_mouse(PointerEvent::Released { position: at(1800.0) });
    assert_eq!(away.action, WidgetAction::None);
}

#[test]
fn a_new_count_of_world_clocks_rebuilds_the_zones_and_a_new_reading_does_not() {
    use super::Bar;
    use crate::ui::widgets::WorldReading;
    let look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
    let mut bar = Bar::new(look, crate::locale::Catalog::english());
    let reading = |place: &str, time: &str| WorldReading {
        place: place.to_owned(),
        time: time.to_owned(),
        offset: String::new(),
    };
    let world = |bar: &Bar| {
        bar.zones
            .iter()
            .flatten()
            .find_map(|(kind, _)| match kind {
                ModuleKind::WorldClocks(count) => Some(*count),
                _ => None,
            })
    };
    assert_eq!(world(&bar), None);
    assert!(bar.set_world_clocks(vec![reading("Tokyo", "09:00"), reading("Toronto", "20:00")]));
    assert_eq!(world(&bar), Some(2));
    assert!(bar.set_world_clocks(vec![reading("Tokyo", "09:01"), reading("Toronto", "20:01")]));
    assert_eq!(world(&bar), Some(2));
    assert!(bar.set_world_clocks(vec![reading("Tokyo", "09:01")]));
    assert_eq!(world(&bar), Some(1));
    assert!(!bar.set_world_clocks(vec![reading("Tokyo", "09:01")]), "nothing new, nothing to paint");
}

#[test]
fn the_cluster_footprint_is_pinned_for_every_set_of_icons_and_placement() {
    use crate::config::{StatusIcon, StatusIcons};
    let set = |icons: &[StatusIcon]| icons.iter().fold(StatusIcons::NONE, |set, icon| set.with(*icon));
    let three = StatusIcons::ALL;
    let two = [set(&[StatusIcon::Network, StatusIcon::Volume]), set(&[StatusIcon::Volume, StatusIcon::Battery])];
    let one = [set(&[StatusIcon::Network]), set(&[StatusIcon::Volume]), set(&[StatusIcon::Battery])];
    for mut spec in every_spec() {
        let wanted: [f32; 3] = match (spec.edge.is_horizontal(), spec.is_wide()) {
            (true, _) => [40.0, 66.0, 92.0],
            (false, false) => [28.0, 56.0, 84.0],
            (false, true) => [28.0, 60.0, 92.0],
        };
        let lengths = |spec: &super::spec::BarSpec| {
            let end = [module(ModuleKind::QuickSettings), module(ModuleKind::Clock)];
            let layout = lay_out(spec, bar_size(spec, 1920.0, 1080.0), &[], &end, &WindowListInput::default());
            let cluster = layout.elements.iter().find(|element| element.kind == ModuleKind::QuickSettings);
            let visual = cluster.expect("the cluster").visual;
            if spec.edge.is_horizontal() { visual.width() } else { visual.height() }
        };
        for (icons, length) in [(vec![three], wanted[2]), (two.to_vec(), wanted[1]), (one.to_vec(), wanted[0])] {
            for set in icons {
                spec.status_icons = set;
                let found = lengths(&spec);
                assert!((found - length).abs() < TOLERANCE, "{spec:?}: {found}, not {length}");
            }
        }
    }
}
