//! The bar's side of the window list against a laid-out bar: a button dragged
//! past its neighbours drops into their place, one dropped off the bar or
//! left by the pointer flies home, and a short move is still a click.

// -- Crate Imports --
use super::{centre, click, laid_out_bar, slot, view};
use crate::config::WindowButtons;
use crate::render::LogicalPoint;
use crate::ui::bar::pointer::PointerEvent;
use crate::ui::bar::window_list_bar::WindowButtonHit;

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
