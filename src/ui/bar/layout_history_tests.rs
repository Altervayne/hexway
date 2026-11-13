//! The History element in the bar's layout: on every edge, form, style and
//! size it takes the bell's cell, stands just before the bell and is a button
//! with a hit area of its own; its dot is the bar's to report, only while the
//! element is on the bar.

// -- Crate Imports --
use super::Bar;
use super::layout::{LayoutModule, Zone, lay_out};
use super::layout_tests::{TOLERANCE, bar_size, every_spec, inside, spec};
use super::spec::ModuleKind;
use super::window_list::WindowListInput;
use crate::config::{BarForm, BarLineup, BarModule, BarModules, BarStyle, BarWidth, DockEdge};
use crate::ui::widget::WidgetAction;

fn module(kind: ModuleKind) -> LayoutModule {
    LayoutModule { kind, interactive: kind != ModuleKind::Telemetry }
}

#[test]
fn history_takes_the_bell_s_cell_and_stands_just_before_it_on_every_bar() {
    let start = [module(ModuleKind::StartButton)];
    let end = [
        module(ModuleKind::Telemetry),
        module(ModuleKind::Clock),
        module(ModuleKind::History),
        module(ModuleKind::Bell),
    ];
    for spec in every_spec() {
        let size = bar_size(&spec, 1920.0, 1080.0);
        let layout = lay_out(&spec, size, &start, &end, &WindowListInput::default());
        let find = |kind| layout.elements.iter().find(|element| element.kind == kind).unwrap_or_else(|| panic!("{spec:?}: {kind:?}"));
        let (history, bell) = (find(ModuleKind::History), find(ModuleKind::Bell));
        let horizontal = spec.edge.is_horizontal();
        let along = |rect: crate::render::LogicalRect| if horizontal { (rect.left, rect.right) } else { (rect.top, rect.bottom) };
        assert_eq!(
            (history.visual.width(), history.visual.height()),
            (bell.visual.width(), bell.visual.height()),
            "{spec:?}: the bell's footprint"
        );
        assert!(along(history.visual).1 <= along(bell.visual).0 + TOLERANCE, "{spec:?}: just before the bell");
        let (history_hit, bell_hit) = (history.hit.expect("a button"), bell.hit.expect("a button"));
        assert!(along(history_hit).1 <= along(bell_hit).0 + TOLERANCE, "{spec:?}: hit areas apart");
        assert!(inside(history.visual, crate::render::LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: size.height }), "{spec:?}");
        if !horizontal && !spec.is_wide() {
            assert_eq!(history.visual.height(), 40.0, "{spec:?}: the slim cell");
        }
    }
}

#[test]
fn a_click_on_history_asks_to_open_it() {
    use super::pointer::PointerEvent;
    let look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
    let mut bar = Bar::new(look, crate::locale::Catalog::english());
    let (start, end) = (bar.modules_for(Zone::Start), bar.modules_for(Zone::End));
    let layout = lay_out(&look, bar_size(&look, 1920.0, 1080.0), &start, &end, &WindowListInput::default());
    let hit = layout.elements.iter().find(|element| element.kind == ModuleKind::History).and_then(|element| element.hit).expect("a hit area");
    bar.layout = layout;
    let at = crate::render::LogicalPoint { x: (hit.left + hit.right) / 2.0, y: (hit.top + hit.bottom) / 2.0 };
    let pressed = bar.on_mouse(PointerEvent::Pressed { position: at });
    assert_eq!(pressed.pressed_opens, Some(WidgetAction::OpenHistory), "a status element: the press is seen as one");
    let released = bar.on_mouse(PointerEvent::Released { position: at });
    assert_eq!(released.action, WidgetAction::OpenHistory);
}

#[test]
fn the_dot_is_reported_only_while_the_element_is_on_the_bar() {
    let mut look = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
    let bar = Bar::new(look, crate::locale::Catalog::english());
    assert!(bar.set_history_unseen(true), "on the bar: a repaint");
    assert!(!bar.set_history_unseen(true), "no change");
    assert!(bar.set_history_unseen(false));
    look.lineup = BarLineup::home(BarModules::of(&[BarModule::StartButton, BarModule::Clock]));
    let without = Bar::new(look, crate::locale::Catalog::english());
    assert!(!without.set_history_unseen(true), "not on this bar: nothing to repaint");
}
