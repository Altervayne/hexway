//! The bar's side of the window list against a laid-out bar: a title repaints
//! only the buttons that draw it, the list holds still under the pointer, and
//! a placeholder left by a slot that went away takes no click.

// -- Crate Imports --
use super::Bar;
use super::layout_tests::{bar_size, every_spec};
use super::pointer::PointerEvent;
use super::spec::{BarSpec, ModuleKind};
use super::window_list::{WindowListView, WindowSlot};
use super::window_list_bar::WindowButtonHit;
use super::window_list_tests::lay_out_with_list;
use crate::config::WindowButtons;
use crate::render::LogicalPoint;

fn slot(key: u64, label: &str) -> WindowSlot {
    WindowSlot {
        key,
        icon: None,
        initial: 'A',
        label: label.to_owned(),
        windows: 1,
        active: false,
        attention: false,
        hung: false,
        starting: false,
    }
}

fn view(slots: Vec<WindowSlot>, buttons: WindowButtons) -> WindowListView {
    WindowListView {
        slots,
        buttons: Some(buttons),
    }
}

/// A horizontal bar that is not Wide, laid out with the slots `1..=slots`.
fn laid_out_bar(slots: usize) -> Bar {
    let spec = every_spec()
        .into_iter()
        .find(|spec| !spec.is_wide() && spec.edge.is_horizontal())
        .expect("a horizontal spec");
    let size = bar_size(&spec, 1920.0, 1080.0);
    let mut bar = Bar::new(spec);
    bar.layout = lay_out_with_list(&spec, size, slots);
    bar
}

/// The middle of the hit area of the button for `key`.
fn centre(bar: &Bar, key: u64) -> LogicalPoint {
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
    let mut bar = Bar::new(wide);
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
fn under_the_pointer_a_gone_slot_is_an_inert_placeholder_until_it_leaves() {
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
    let without = view(vec![slot(1, "a"), slot(3, "a")], WindowButtons::Icons);
    assert!(bar.set_window_list(without));
    assert!(bar.window_list.is_placeholder(2));
    assert_eq!(click(&mut bar, gone), None);
    let kept = centre(&bar, 1);
    assert_eq!(click(&mut bar, kept), Some(WindowButtonHit::Slot(1)));
    assert!(bar.on_mouse(PointerEvent::Exited).needs_redraw);
    assert!(!bar.window_list.is_placeholder(2));
    assert!(bar.window_list.slot(2).is_none());
}
