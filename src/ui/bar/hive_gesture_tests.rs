//! The bar's hive gestures. A button dragged onto another or onto a hive:
//! resting over the middle half of another app's button aims there and asks
//! for the rest to be timed, an armed release makes a new hive and only
//! reorders before the arm, a hive takes the dragged windows, and a button
//! with no window never aims. A Wide bar's hive row folds its members out
//! from its far cell, and each member's row names what it is.

// -- Crate Imports --
use super::hives::HiveFace;
use super::pointer::PointerEvent;
use super::window_list::WindowSlot;
use super::window_list_pointer_tests::{laid_out_bar, slot, view};
use super::{MergeDrop, MergeTarget};
use crate::config::WindowButtons;
use crate::render::LogicalPoint;

fn slots(count: u64) -> Vec<WindowSlot> {
    (1..=count).map(|key| slot(key, "a")).collect()
}

/// The middle of the drawn button for `key`, which the ridden button's
/// centre is measured against.
fn drawn_centre(bar: &super::Bar, key: u64) -> LogicalPoint {
    let visual = bar
        .layout
        .elements
        .iter()
        .find(|element| element.path.item == key)
        .expect("the button is laid out")
        .visual;
    LogicalPoint {
        x: (visual.left + visual.right) / 2.0,
        y: (visual.top + visual.bottom) / 2.0,
    }
}

#[test]
fn resting_on_a_button_aims_and_an_armed_release_makes_a_hive() {
    let mut bar = laid_out_bar(3);
    bar.set_window_list(view(slots(3), WindowButtons::Icons));
    let first = drawn_centre(&bar, 1);
    let onto = LogicalPoint {
        x: drawn_centre(&bar, 2).x - 3.0,
        ..first
    };
    bar.on_mouse(PointerEvent::Pressed { position: first });
    let rested = bar.on_mouse(PointerEvent::Moved { position: onto });
    assert!(rested.merge_rest);
    assert_eq!(bar.merge_aim(), Some((MergeTarget::Button(2), false)));
    let again = bar.on_mouse(PointerEvent::Moved { position: onto });
    assert!(!again.merge_rest, "the same rest is timed once");
    assert!(bar.arm_merge());
    assert!(!bar.arm_merge());
    let dropped = bar.on_mouse(PointerEvent::Released { position: onto });
    assert_eq!(dropped.merge, Some(MergeDrop::NewHive { dragged: 1, with: 2 }));
    assert_eq!(dropped.reorder, None);
    assert!(dropped.flying_home);
}

#[test]
fn a_release_before_the_arm_only_reorders_and_a_hive_takes_the_windows() {
    let mut bar = laid_out_bar(3);
    bar.set_window_list(view(slots(3), WindowButtons::Icons));
    let first = drawn_centre(&bar, 1);
    let onto = LogicalPoint {
        x: drawn_centre(&bar, 2).x - 3.0,
        ..first
    };
    bar.on_mouse(PointerEvent::Pressed { position: first });
    bar.on_mouse(PointerEvent::Moved { position: onto });
    let early = bar.on_mouse(PointerEvent::Released { position: onto });
    assert_eq!(early.merge, None);
    assert!(early.reorder.is_some());

    let mut bar = laid_out_bar(3);
    let mut hived = slots(3);
    hived[0].hive = Some(HiveFace {
        monogram: "W".to_owned(),
        glyph: None,
        color: None,
        segments: Vec::new(),
        count: None,
        changed: false,
    });
    bar.set_window_list(view(hived, WindowButtons::Icons));
    let third = drawn_centre(&bar, 3);
    let hive = LogicalPoint {
        x: drawn_centre(&bar, 1).x,
        ..third
    };
    bar.on_mouse(PointerEvent::Pressed { position: third });
    bar.on_mouse(PointerEvent::Moved { position: hive });
    assert_eq!(bar.merge_aim(), Some((MergeTarget::Hive(1), false)));
    bar.arm_merge();
    let dropped = bar.on_mouse(PointerEvent::Released { position: hive });
    assert_eq!(dropped.merge, Some(MergeDrop::AddToHive { dragged: 3, hive: 1 }));
}

#[test]
fn a_button_with_no_window_never_aims() {
    let mut bar = laid_out_bar(3);
    let mut pinned = slots(3);
    pinned[0].windows = 0;
    bar.set_window_list(view(pinned, WindowButtons::Icons));
    let first = drawn_centre(&bar, 1);
    let onto = LogicalPoint {
        x: drawn_centre(&bar, 2).x - 3.0,
        ..first
    };
    bar.on_mouse(PointerEvent::Pressed { position: first });
    bar.on_mouse(PointerEvent::Moved { position: onto });
    assert_eq!(bar.merge_aim(), None);
}

#[test]
fn a_wide_hive_row_folds_its_members_out_from_its_cell_and_a_closed_one_names_its_row() {
    use super::layout_tests::{bar_size, every_spec};
    use super::spec::BarSpec;
    use super::window_list::{MemberRow, WindowChild};
    use super::window_list_bar::WindowButtonHit;
    let wide = every_spec().into_iter().find(BarSpec::is_wide).expect("a wide spec");
    let size = bar_size(&wide, 1920.0, 1080.0);
    let mut bar = super::Bar::new(wide, crate::locale::Catalog::english());
    let member = |key: u64, window: Option<isize>| WindowChild {
        key,
        window,
        title: "Notes".to_owned(),
        active: false,
        member: Some(MemberRow {
            icon: None,
            initial: 'N',
            color: None,
        }),
        badge: Default::default(),
        hung: false,
    };
    let mut hive = slot(1, "Writing");
    hive.hive = Some(HiveFace {
        monogram: "W".to_owned(),
        glyph: None,
        color: None,
        segments: vec![super::hives::HiveSegment::Open, super::hives::HiveSegment::Closed],
        count: Some((1, 2)),
        changed: false,
    });
    hive.children = vec![member(20, Some(701)), member(21, None)];
    bar.set_window_list(view(vec![hive, slot(2, "Mail")], WindowButtons::Icons));
    bar.layout = super::layout::lay_out(
        &wide,
        size,
        &bar.modules_for(super::layout::Zone::Start),
        &bar.modules_for(super::layout::Zone::End),
        &bar.window_list_input(),
    );
    let click = |bar: &mut super::Bar, at: LogicalPoint| {
        bar.on_mouse(PointerEvent::Pressed { position: at });
        bar.on_mouse(PointerEvent::Released { position: at }).window_click
    };
    let row = bar.layout.elements.iter().find(|element| element.path.item == 1).expect("the row").visual;
    let cell = super::hives::expand_cell(row);
    let on_cell = LogicalPoint {
        x: (cell.left + cell.right) / 2.0,
        y: (cell.top + cell.bottom) / 2.0,
    };
    assert_eq!(click(&mut bar, on_cell), Some(WindowButtonHit::Expand(1)));
    let (name, open, closed) = (drawn_centre(&bar, 1), drawn_centre(&bar, 20), drawn_centre(&bar, 21));
    assert_eq!(click(&mut bar, name), Some(WindowButtonHit::Slot(1)));
    assert_eq!(click(&mut bar, open), Some(WindowButtonHit::Child { slot: 1, window: 701 }));
    assert_eq!(click(&mut bar, closed), Some(WindowButtonHit::ClosedMember { hive: 1, row: 21 }));
}

#[test]
fn only_the_middle_half_of_another_button_with_windows_is_aimed_at() {
    let mut bar = laid_out_bar(3);
    bar.set_window_list(view(slots(3), WindowButtons::Icons));
    let (first, second) = (drawn_centre(&bar, 1), drawn_centre(&bar, 2));
    let width = second.x - first.x;
    bar.on_mouse(PointerEvent::Pressed { position: first });
    let edge = LogicalPoint {
        x: second.x - width * 0.4,
        ..first
    };
    let rested = bar.on_mouse(PointerEvent::Moved { position: edge });
    assert!(bar.is_dragging());
    assert_eq!(bar.merge_aim(), None, "the outer quarter reorders and never aims");
    assert!(!rested.merge_rest);
    bar.on_mouse(PointerEvent::Moved {
        position: drawn_centre(&bar, 3),
    });
    bar.on_mouse(PointerEvent::Moved { position: first });
    assert_eq!(bar.merge_aim(), None, "the dragged button never aims at its own place");

    let mut bar = laid_out_bar(3);
    let mut pinned = slots(3);
    pinned[1].windows = 0;
    bar.set_window_list(view(pinned, WindowButtons::Icons));
    let first = drawn_centre(&bar, 1);
    let onto = LogicalPoint {
        x: drawn_centre(&bar, 2).x - 3.0,
        ..first
    };
    bar.on_mouse(PointerEvent::Pressed { position: first });
    bar.on_mouse(PointerEvent::Moved { position: onto });
    assert!(bar.is_dragging());
    assert_eq!(bar.merge_aim(), None, "an app not running is never aimed at");
}

#[test]
fn an_aim_arms_once_and_a_new_target_starts_its_rest_over() {
    let mut bar = laid_out_bar(4);
    bar.set_window_list(view(slots(4), WindowButtons::Icons));
    let first = drawn_centre(&bar, 1);
    assert!(!bar.arm_merge(), "nothing aimed arms nothing");
    bar.on_mouse(PointerEvent::Pressed { position: first });
    let onto = LogicalPoint {
        x: drawn_centre(&bar, 2).x - 3.0,
        ..first
    };
    assert!(bar.on_mouse(PointerEvent::Moved { position: onto }).merge_rest);
    assert!(bar.arm_merge());
    assert_eq!(bar.merge_aim(), Some((MergeTarget::Button(2), true)));
    let away = LogicalPoint {
        x: (drawn_centre(&bar, 2).x + drawn_centre(&bar, 3).x) / 2.0,
        ..first
    };
    bar.on_mouse(PointerEvent::Moved { position: away });
    assert!(!bar.arm_merge(), "leaving the target drops its arm");
    assert!(bar.cancel_drag());
    assert_eq!(bar.merge_aim(), None);
    assert!(!bar.arm_merge(), "a drag flying home never arms");
    assert!(!bar.is_dragging());
}

#[test]
fn only_a_lifted_drag_still_under_way_arms_its_aim() {
    use super::drag_merge::MergeAim;
    let aim = Some(MergeAim {
        target: MergeTarget::Button(2),
        armed: false,
    });
    let mut bar = laid_out_bar(3);
    bar.set_window_list(view(slots(3), WindowButtons::Icons));
    let first = drawn_centre(&bar, 1);
    bar.on_mouse(PointerEvent::Pressed { position: first });
    bar.drag.merge = aim;
    assert!(!bar.arm_merge(), "a press not yet lifted never arms");
    let onto = LogicalPoint {
        x: drawn_centre(&bar, 2).x - 3.0,
        ..first
    };
    bar.on_mouse(PointerEvent::Moved { position: onto });
    assert!(bar.cancel_drag());
    bar.drag.merge = aim;
    assert!(!bar.arm_merge(), "a drag flying home never arms");
    assert_eq!(bar.on_mouse(PointerEvent::Released { position: onto }).merge, None);
}
