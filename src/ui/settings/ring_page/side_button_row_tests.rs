//! The side button's switch and the choice of the button it shows, over a real
//! settings file: written, reset with the page, and locked by config.ini.

// -- Crate Imports --
use super::sample_tests::Desk;
use crate::config::{SideButton, reload_config_file, reset_operations};
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::start::StartKey;

/// One item.
const ONE: &str = "[ring_item.a]\nslot = 1\ntarget = builtin:lock\n";

#[test]
fn undo_brings_the_switch_and_the_button_chosen_back() {
    let mut desk = Desk::new(ONE);
    let act = |desk: &mut Desk, target| {
        let outcome = desk.view.activate(target, std::time::Instant::now());
        desk.act(outcome);
    };
    let (switch, forward) = (Target::Toggle(RowId::RingSideButton), Target::Segment(RowId::RingSideChoice, 1));
    for target in [switch, forward, switch] {
        act(&mut desk, target);
    }
    assert_eq!(desk.view.model.settings.ring.side_button, SideButton::Off);
    desk.key(StartKey::Undo);
    assert_eq!(desk.view.model.settings.ring.side_button, SideButton::Forward);
    desk.view.pending_row = Some(RowId::RingSideButton);
    desk.draw();
    for target in [switch, forward] {
        assert!(desk.view.hits.iter().any(|(_, hit)| *hit == target), "{target:?} shows");
    }
}

#[test]
fn the_side_button_switches_on_with_back_shows_which_and_switches_off() {
    let mut desk = Desk::new(ONE);
    let (switch, forward) = (Target::Toggle(RowId::RingSideButton), Target::Segment(RowId::RingSideChoice, 1));
    let shows = |desk: &Desk, target: Target| desk.view.hits.iter().any(|(_, hit)| *hit == target);
    let written = |desk: &Desk| desk.file().into_iter().find(|line| line.starts_with("side_button"));
    desk.view.pending_row = Some(RowId::RingSideButton);
    desk.draw();
    assert!(shows(&desk, switch) && !shows(&desk, forward), "off, there is nothing to choose");
    for (target, side, line) in [
        (switch, SideButton::Back, Some("side_button = back")),
        (forward, SideButton::Forward, Some("side_button = forward")),
        (switch, SideButton::Off, None),
    ] {
        let outcome = desk.view.activate(target, std::time::Instant::now());
        desk.act(outcome);
        desk.draw();
        assert_eq!(desk.view.model.settings.ring.side_button, side);
        assert_eq!(written(&desk).filter(|_| line.is_some()).as_deref(), line);
        assert_eq!(shows(&desk, forward), side != SideButton::Off);
    }
    let outcome = desk.view.activate(switch, std::time::Instant::now());
    desk.act(outcome);
    let reset: Vec<_> = Page::QuickRing.keys().into_iter().flat_map(reset_operations).collect();
    let after = desk.store.with_operations(&reset).expect("applies").0;
    assert!(!after.line_texts().iter().any(|line| line.starts_with("side_button")), "off again with the page");

    let config = reload_config_file(Some(b"[quick_ring]\nside_button = forward\n")).expect("read");
    let mut desk = Desk::with_config(ONE, config);
    desk.view.pending_row = Some(RowId::RingSideButton);
    desk.draw();
    assert!(!shows(&desk, switch) && !shows(&desk, forward));
    assert!(shows(&desk, Target::LockOpen(RowId::RingSideButton)));
}
