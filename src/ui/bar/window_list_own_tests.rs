//! Hexway's own button and a hive's on a bar with the windows' buttons: the
//! own one drags as they do, a hive's never, and a drop counts only the
//! buttons a drag can move, so the order the application keeps (and the pins
//! it saves) lands where the button was let go.

// -- Crate Imports --
use super::hives::HiveFace;
use super::pointer::PointerEvent;
use super::window_list::WindowSlot;
use super::window_list_pointer_tests::{centre, laid_out_bar, slot, view};
use crate::config::WindowButtons;
use crate::render::LogicalPoint;

#[test]
fn hexways_own_button_drags_among_the_windows_buttons_and_they_past_it() {
    let own_bar = || {
        let mut bar = laid_out_bar(4);
        let mut slots: Vec<WindowSlot> = (1..=4).map(|key| slot(key, "a")).collect();
        slots[0].own = true;
        bar.set_window_list(view(slots, WindowButtons::Icons));
        bar
    };
    for (dragged, over, past, shown, index) in [(1, 3, 10.0, [2, 3, 1, 4], 2), (4, 1, -10.0, [4, 1, 2, 3], 0)] {
        let mut bar = own_bar();
        let onto = centre(&bar, over);
        let onto = LogicalPoint { x: onto.x + past, ..onto };
        let from = centre(&bar, dragged);
        bar.on_mouse(PointerEvent::Pressed { position: from });
        bar.on_mouse(PointerEvent::Moved { position: onto });
        assert!(bar.is_dragging());
        assert_eq!(bar.shown_order(vec![1, 2, 3, 4]), shown);
        assert_eq!(bar.on_mouse(PointerEvent::Released { position: onto }).reorder, Some((dragged, index)));
    }
}

#[test]
fn a_hives_button_stays_fixed_and_a_drop_counts_only_the_windows_buttons() {
    let mut bar = laid_out_bar(4);
    let mut slots: Vec<WindowSlot> = (1..=4).map(|key| slot(key, "a")).collect();
    slots[0].hive = Some(HiveFace {
        monogram: "W".to_owned(),
        glyph: None,
        color: None,
        segments: Vec::new(),
        count: None,
        changed: false,
    });
    bar.set_window_list(view(slots, WindowButtons::Icons));
    let hive = centre(&bar, 1);
    let past = LogicalPoint {
        x: centre(&bar, 3).x + 10.0,
        ..hive
    };
    bar.on_mouse(PointerEvent::Pressed { position: hive });
    bar.on_mouse(PointerEvent::Moved { position: past });
    assert!(!bar.is_dragging(), "a hive's button stays put");
    bar.on_mouse(PointerEvent::Released { position: past });

    let onto = LogicalPoint {
        x: centre(&bar, 2).x - 10.0,
        ..hive
    };
    bar.on_mouse(PointerEvent::Pressed {
        position: centre(&bar, 4),
    });
    bar.on_mouse(PointerEvent::Moved { position: onto });
    assert_eq!(bar.shown_order(vec![1, 2, 3, 4]), [1, 4, 2, 3]);
    let dropped = bar.on_mouse(PointerEvent::Released { position: onto });
    assert_eq!(dropped.reorder, Some((4, 0)));
}
