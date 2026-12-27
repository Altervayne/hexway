//! The History panel's copies that take time and its focus: a still's row
//! says "Copied" only once told, or that it was not copied; leaving the panel
//! takes the focus back unless a key ringed it; the wheel repaints when the
//! hover moved; the ring reaches the header's link; the pictures are decoded
//! for the pixels the well draws; and the action under the pointer is named
//! for its tip.

// -- Crate Imports --
use super::input_tests::{action, action_at, centre, click, panel_of, row, rows};
use super::{HistoryFeed, HistoryPanel, RowAct, layout};
use crate::config::ModuleSet;
use crate::render::DpiScale;
use crate::ui::status::panel_input::{PanelAction, PanelKey, PanelPointer};

#[test]
fn a_still_says_copied_only_when_told_it_was_and_not_copied_when_it_was_not() {
    let still = row(5, Some(action(RowAct::Open, true)), &[action(RowAct::CopyImage, true)]);
    let mut panel = panel_of(vec![still]);
    let asked = click(&mut panel, action_at(0, 0, 1));
    assert!(!asked.dismiss && asked.action == Some(PanelAction::CopyHistoryEntry(5)));
    assert!(!panel.says_copied(0), "nothing is said before the clipboard answers");
    assert!(panel.set_copied(5, false));
    assert_eq!(panel.copy_state(0), Some(false));
    assert!(!panel.tick() && panel.tick(), "it runs down on the second tick");
    assert!(panel.set_copied(5, true));
    assert_eq!(panel.copy_state(0), Some(true), "a failed copy says so");
    assert_eq!(click(&mut panel, action_at(0, 0, 1)).action, None, "a click where the actions were does nothing");
    assert!(!panel.set_copied(99, false), "a row that left is not marked");
    panel.on_key(PanelKey::Home);
    panel.tick();
    panel.tick();
    assert_eq!(panel.on_key(PanelKey::Copy).action, Some(PanelAction::CopyHistoryEntry(5)));
    assert!(!panel.says_copied(0), "Ctrl+C on a still waits too");
}

#[test]
fn leaving_the_panel_takes_the_focus_back_unless_a_key_put_a_ring_on_it() {
    let mut panel = panel_of(rows());
    panel.on_pointer(PanelPointer::Moved(centre(0)));
    assert_eq!(panel.focus, Some(0));
    assert!(panel.on_pointer(PanelPointer::Exited).redraw);
    assert_eq!(panel.focus, None, "Enter and Ctrl+C find no row");
    assert_eq!(panel.on_key(PanelKey::Enter).action, None);
    assert_eq!(panel.on_key(PanelKey::Copy).action, None);
    panel.on_key(PanelKey::Down);
    panel.on_pointer(PanelPointer::Exited);
    assert_eq!(panel.focus, Some(0), "a ringed row keeps it");
}

#[test]
fn the_wheel_repaints_when_the_pointer_lands_on_another_row_though_nothing_scrolled() {
    let mut panel = panel_of(rows());
    panel.on_pointer(PanelPointer::Moved(centre(0)));
    let moved = panel.on_pointer(PanelPointer::Wheel { position: centre(2), delta: -120 });
    assert!(moved.redraw, "all rows show, yet the hover changed");
    assert!(!panel.on_pointer(PanelPointer::Wheel { position: centre(2), delta: -120 }).redraw, "and nothing changed the second time");
}

#[test]
fn the_ring_reaches_the_header_link_by_tab_or_up_from_the_first_row_and_enter_opens_the_window() {
    let mut panel = panel_of(rows());
    panel.on_key(PanelKey::Down);
    assert!(panel.on_key(PanelKey::Up).redraw && panel.link_focus, "up from the first row");
    assert_eq!(panel.on_key(PanelKey::Copy).action, None, "the link has nothing to copy");
    let opened = panel.on_key(PanelKey::Enter);
    assert!(opened.dismiss && opened.action == Some(PanelAction::OpenHistoryWindow));
    panel.on_key(PanelKey::Down);
    assert!(!panel.link_focus && panel.focus == Some(0), "down goes back to the rows");
    panel.on_key(PanelKey::Tab { back: false });
    assert!(panel.link_focus, "Tab goes to the link");
    panel.on_key(PanelKey::Tab { back: false });
    assert!(!panel.link_focus && panel.focus == Some(0), "and Tab back to the first row");
    panel.on_key(PanelKey::Tab { back: true });
    assert!(panel.link_focus);
    assert!(panel.on_key(PanelKey::Escape).dismiss);
    panel.on_pointer(PanelPointer::Moved(centre(1)));
    assert!(!panel.link_focus, "the pointer takes the ring off the link");
    let mut empty = panel_of(Vec::new());
    empty.on_key(PanelKey::Tab { back: false });
    assert_eq!(empty.on_key(PanelKey::Enter).action, Some(PanelAction::OpenHistoryWindow), "even with nothing listed");
}

#[test]
fn a_panel_opened_from_the_keyboard_has_its_first_row_ringed_at_once_or_when_the_list_brings_one() {
    let mut panel = panel_of(rows());
    panel.focus_first_row();
    assert_eq!(panel.focus, Some(0));
    assert!(panel.ring, "the ring shows");
    assert_eq!(panel.on_key(PanelKey::Enter).action, Some(PanelAction::OpenHistoryEntry(1)), "Enter acts on it");
    let mut empty = panel_of(Vec::new());
    empty.focus_first_row();
    assert_eq!(empty.focus, None, "nothing to ring yet");
    assert!(empty.set_feed(HistoryFeed { rows: rows(), capture_key: None, not_added: ModuleSet::NONE }));
    assert_eq!((empty.focus, empty.ring), (Some(0), true), "the first row takes it once there is one");
    let mut touched = panel_of(Vec::new());
    touched.focus_first_row();
    touched.on_key(PanelKey::Down);
    touched.set_feed(HistoryFeed { rows: rows(), capture_key: None, not_added: ModuleSet::NONE });
    assert_eq!(touched.focus, None, "a key pressed since cancels the wait");
}

#[test]
fn the_pictures_are_decoded_for_the_exact_pixels_the_well_draws_at_every_scale() {
    for percent in [100u32, 125, 150, 175, 200, 300] {
        let scale = DpiScale::from_dots_per_inch(96 * percent / 100);
        let (width, height) = HistoryPanel::picture_pixels(scale);
        let well = layout::row_well(0.0, layout::HEADER);
        let pixel = scale.device_pixel();
        let drawn = |dips: f32| ((dips - 2.0 * pixel) / pixel).round() as u32;
        assert_eq!((width, height), (drawn(well.width()), drawn(well.height())), "{percent} percent");
    }
}

#[test]
fn the_action_under_the_pointer_is_named_with_its_place_for_its_tip() {
    let mut panel = panel_of(rows());
    assert!(panel.hovered_action().is_none());
    panel.on_pointer(PanelPointer::Moved(action_at(0, 1, 2)));
    let (act, rect) = panel.hovered_action().expect("over Show in folder");
    assert_eq!(act, RowAct::ShowInFolder);
    assert!(rect.contains(action_at(0, 1, 2)));
    panel.on_pointer(PanelPointer::Moved(action_at(1, 0, 2)));
    assert!(panel.hovered_action().is_none(), "a greyed action has no tip");
}
