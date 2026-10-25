//! The bar's side of the window list against a laid-out bar: a title repaints
//! only the buttons that draw it, and a new view lands at once under a resting
//! pointer, leaving no button hovered where the pointer no longer is.

// -- Crate Imports --
use super::Bar;
use super::layout_tests::{bar_size, every_spec};
use super::pointer::PointerEvent;
use super::spec::{BarSpec, ModuleKind};
use super::window_list::{WindowChild, WindowListView, WindowSlot};
use super::window_list_bar::WindowButtonHit;
use super::window_list_tests::lay_out_with_list;
use crate::config::WindowButtons;
use crate::render::LogicalPoint;

pub(super) fn slot(key: u64, label: &str) -> WindowSlot {
    WindowSlot {
        key,
        icon: None,
        initial: 'A',
        label: label.to_owned(),
        windows: 1,
        active: false,
        attention: false,
        watched: false,
        hung: false,
        starting: false,
        children: Vec::new(),
        hive: None,
        hive_tab: None,
        own: false,
        face: None,
        badge: Default::default(),
    }
}

pub(super) fn view(slots: Vec<WindowSlot>, buttons: WindowButtons) -> WindowListView {
    WindowListView {
        slots,
        buttons: Some(buttons),
    }
}

/// A horizontal bar that is not Wide, laid out with the slots `1..=slots`.
pub(super) fn laid_out_bar(slots: usize) -> Bar {
    let spec = every_spec()
        .into_iter()
        .find(|spec| !spec.is_wide() && spec.edge.is_horizontal())
        .expect("a horizontal spec");
    let size = bar_size(&spec, 1920.0, 1080.0);
    let mut bar = Bar::new(spec, crate::locale::Catalog::english());
    bar.layout = lay_out_with_list(&spec, size, slots);
    bar.bar_size = size;
    bar
}

/// The middle of the hit area of the button for `key`.
pub(super) fn centre(bar: &Bar, key: u64) -> LogicalPoint {
    let hit = bar
        .layout
        .elements
        .iter()
        .find(|element| element.kind == ModuleKind::WindowList && element.path.item == key)
        .and_then(|element| element.hit)
        .expect("the button is laid out");
    LogicalPoint {
        x: (hit.left + hit.right) / 2.0,
        y: (hit.top + hit.bottom) / 2.0,
    }
}

fn click(bar: &mut Bar, at: LogicalPoint) -> Option<WindowButtonHit> {
    bar.on_mouse(PointerEvent::Pressed { position: at });
    bar.on_mouse(PointerEvent::Released { position: at })
        .window_click
}

#[test]
fn a_wide_bar_repaints_when_a_drawn_title_changes() {
    let wide = every_spec()
        .into_iter()
        .find(BarSpec::is_wide)
        .expect("a wide spec");
    let mut bar = Bar::new(wide, crate::locale::Catalog::english());
    bar.set_window_list(view(vec![slot(1, "build 1%")], WindowButtons::Icons));
    assert!(bar.set_window_list(view(vec![slot(1, "build 2%")], WindowButtons::Icons)));
}

#[test]
fn adaptive_buttons_repaint_for_a_title_only_while_their_labels_fit() {
    let mut roomy = laid_out_bar(3);
    assert!(roomy.layout.list_labelled);
    let three = |label: &str| {
        let slots = (1..=3).map(|key| slot(key, label)).collect();
        view(slots, WindowButtons::Adaptive)
    };
    roomy.set_window_list(three("build 1%"));
    assert!(roomy.set_window_list(three("build 2%")));
    let mut crowded = laid_out_bar(60);
    assert!(!crowded.layout.list_labelled);
    let sixty = |label: &str| {
        let slots = (1..=60).map(|key| slot(key, label)).collect();
        view(slots, WindowButtons::Adaptive)
    };
    crowded.set_window_list(sixty("build 1%"));
    assert!(!crowded.set_window_list(sixty("build 2%")));
}

#[test]
fn under_a_resting_pointer_a_view_lands_at_once_and_no_button_stays_hovered() {
    let mut bar = laid_out_bar(3);
    let all = || {
        view(
            (1..=3).map(|key| slot(key, "a")).collect(),
            WindowButtons::Icons,
        )
    };
    bar.set_window_list(all());
    let gone = centre(&bar, 2);
    bar.on_mouse(PointerEvent::Moved { position: gone });
    assert_eq!(bar.hovered_window_button(), Some(WindowButtonHit::Slot(2)));
    let without = view(vec![slot(1, "a"), slot(3, "a")], WindowButtons::Icons);
    assert!(bar.set_window_list(without));
    assert!(!bar.window_list.is_placeholder(2) && bar.window_list.slot(2).is_none(), "gone at once");
    assert_eq!(bar.hovered_window_button(), None, "the pointer may rest on another button now");
    let with_new = view(vec![slot(1, "a"), slot(3, "a"), slot(4, "a")], WindowButtons::Icons);
    assert!(bar.set_window_list(with_new));
    assert!(bar.window_list.slot(4).is_some(), "a new window's button shows at once");
    let kept = centre(&bar, 1);
    assert_eq!(click(&mut bar, kept), Some(WindowButtonHit::Slot(1)));
}

#[test]
fn a_press_on_one_button_and_a_release_on_the_one_that_moved_under_it_is_no_click() {
    let mut bar = laid_out_bar(3);
    bar.set_window_list(view((1..=3).map(|key| slot(key, "a")).collect(), WindowButtons::Icons));
    let at = centre(&bar, 2);
    bar.on_mouse(PointerEvent::Pressed { position: at });
    // Slot 2's window closed; slot 3 lays out where it stood.
    bar.set_window_list(view(vec![slot(1, "a"), slot(3, "a")], WindowButtons::Icons));
    let mut shifted = lay_out_with_list(&bar.spec, bar.bar_size, 2);
    for element in shifted.elements.iter_mut().filter(|element| element.kind == ModuleKind::WindowList) {
        if element.path.item == 2 {
            element.path.item = 3;
        }
    }
    bar.layout = shifted;
    assert_eq!(bar.window_button_at(at), Some(WindowButtonHit::Slot(3)), "slot 3 is under the pointer now");
    let released = bar.on_mouse(PointerEvent::Released { position: at });
    assert_eq!(released.window_click, None, "the press was on another button");
    assert_eq!(click(&mut bar, at), Some(WindowButtonHit::Slot(3)), "a fresh click on it works");
}

#[test]
fn a_wide_app_row_opens_onto_its_window_rows_and_new_window() {
    let wide = every_spec()
        .into_iter()
        .find(BarSpec::is_wide)
        .expect("a wide spec");
    let size = bar_size(&wide, 1920.0, 1080.0);
    let mut bar = Bar::new(wide, crate::locale::Catalog::english());
    let child = |key: u64, window: Option<isize>| WindowChild {
        key,
        window,
        title: "Notes".to_owned(),
        active: false,
        member: None,
        badge: Default::default(),
        hung: false,
    };
    let mut app = slot(1, "Code");
    app.windows = 2;
    app.children = vec![child(10, Some(501)), child(11, Some(502)), child(12, None)];
    bar.set_window_list(view(vec![app, slot(2, "Mail")], WindowButtons::Icons));
    bar.layout = super::layout::lay_out(
        &wide,
        size,
        &bar.modules_for(super::layout::Zone::Start),
        &bar.modules_for(super::layout::Zone::End),
        &bar.window_list_input(),
    );
    let order: Vec<u64> = bar
        .window_elements()
        .map(|element| element.path.item)
        .collect();
    assert_eq!(order, [1, 10, 11, 12, 2]);
    let row = centre(&bar, 11);
    assert_eq!(
        click(&mut bar, row),
        Some(WindowButtonHit::Child {
            slot: 1,
            window: 502
        })
    );
    let new_window = centre(&bar, 12);
    assert_eq!(
        click(&mut bar, new_window),
        Some(WindowButtonHit::NewWindow(1))
    );
}

#[test]
fn a_button_dragged_past_its_neighbours_drops_into_their_place_and_a_short_move_still_clicks() {
    let mut bar = laid_out_bar(3);
    bar.set_window_list(view(
        (1..=3).map(|key| slot(key, "a")).collect(),
        WindowButtons::Icons,
    ));
    let first = centre(&bar, 1);
    let third = centre(&bar, 3);
    bar.on_mouse(PointerEvent::Pressed { position: first });
    let nudge = LogicalPoint {
        x: first.x + 3.0,
        ..first
    };
    bar.on_mouse(PointerEvent::Moved { position: nudge });
    assert!(
        !bar.is_dragging(),
        "a press moved less than 8 DIP is still a click"
    );
    let past = LogicalPoint {
        x: third.x + 10.0,
        ..third
    };
    assert!(
        bar.on_mouse(PointerEvent::Moved { position: past })
            .needs_redraw
    );
    assert!(bar.is_dragging());
    let dropped = bar.on_mouse(PointerEvent::Released { position: past });
    assert_eq!(dropped.reorder, Some((1, 2)));
    assert_eq!(dropped.window_click, None);
    assert_eq!(click(&mut bar, third), Some(WindowButtonHit::Slot(3)));
}

#[test]
fn a_button_dropped_off_the_bar_flies_home_and_nothing_reorders() {
    let mut bar = laid_out_bar(3);
    bar.set_window_list(view(
        (1..=3).map(|key| slot(key, "a")).collect(),
        WindowButtons::Icons,
    ));
    let first = centre(&bar, 1);
    let third = centre(&bar, 3);
    bar.on_mouse(PointerEvent::Pressed { position: first });
    let past = LogicalPoint {
        x: third.x + 10.0,
        ..third
    };
    bar.on_mouse(PointerEvent::Moved { position: past });
    assert!(bar.is_dragging());
    let below = LogicalPoint {
        x: past.x,
        y: bar.bar_size.height + 200.0,
    };
    let dropped = bar.on_mouse(PointerEvent::Released { position: below });
    assert!(dropped.flying_home);
    assert_eq!(dropped.reorder, None);
    assert_eq!(dropped.window_click, None);
    assert!(!bar.is_dragging());
    assert_eq!(
        bar.shown_order(vec![1, 2, 3]),
        [1, 2, 3],
        "every button is going home"
    );
}

#[test]
fn losing_the_pointer_mid_drag_flies_home_until_the_flight_ends() {
    let mut bar = laid_out_bar(3);
    bar.set_window_list(view(
        (1..=3).map(|key| slot(key, "a")).collect(),
        WindowButtons::Icons,
    ));
    let first = centre(&bar, 1);
    let third = centre(&bar, 3);
    bar.on_mouse(PointerEvent::Pressed { position: first });
    let past = LogicalPoint {
        x: third.x + 10.0,
        ..third
    };
    bar.on_mouse(PointerEvent::Moved { position: past });
    assert!(bar.is_dragging());
    let lost = bar.on_mouse(PointerEvent::Exited);
    assert!(lost.flying_home && lost.needs_redraw);
    assert!(!bar.is_dragging());
    assert!(
        bar.drag_hides(1),
        "the dragged button is still on its way home"
    );
    assert!(
        !bar.on_mouse(PointerEvent::Moved { position: first })
            .flying_home,
        "a pointer event never cuts the flight short"
    );
    assert!(bar.drag_hides(1));
    assert!(bar.end_flight());
    assert!(!bar.drag_hides(1));
    assert!(!bar.end_flight());
}
