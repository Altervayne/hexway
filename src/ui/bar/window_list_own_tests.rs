//! Hexway's own button on a bar with the windows' buttons: it never drags,
//! and a drop counts only the buttons a drag can move, so the order the
//! application keeps (and the pins it saves) lands where the button was let
//! go.

// -- Crate Imports --
use super::hives::HiveFace;
use super::pointer::PointerEvent;
use super::window_list::WindowSlot;
use super::window_list_pointer_tests::{centre, laid_out_bar, slot, view};
use crate::config::WindowButtons;
use crate::render::LogicalPoint;

#[test]
fn hexways_own_button_never_drags_and_a_drop_counts_only_the_windows_buttons() {
    let mut bar = laid_out_bar(4);
    let mut slots: Vec<WindowSlot> = (1..=4).map(|key| slot(key, "a")).collect();
    slots[0].own = true;
    bar.set_window_list(view(slots, WindowButtons::Icons));
    let own = centre(&bar, 1);
    let past_own = LogicalPoint {
        x: centre(&bar, 3).x + 10.0,
        ..own
    };
    bar.on_mouse(PointerEvent::Pressed { position: own });
    bar.on_mouse(PointerEvent::Moved { position: past_own });
    assert!(!bar.is_dragging(), "Hexway's own button stays put");
    bar.on_mouse(PointerEvent::Released { position: past_own });

    let last = centre(&bar, 4);
    let first_window = centre(&bar, 2);
    let onto = LogicalPoint {
        x: first_window.x - 10.0,
        ..first_window
    };
    bar.on_mouse(PointerEvent::Pressed { position: last });
    bar.on_mouse(PointerEvent::Moved { position: onto });
    assert!(bar.is_dragging());
    assert_eq!(bar.shown_order(vec![1, 2, 3, 4]), [1, 4, 2, 3]);
    let dropped = bar.on_mouse(PointerEvent::Released { position: onto });
    assert_eq!(
        dropped.reorder,
        Some((4, 0)),
        "first among the windows' buttons"
    );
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
