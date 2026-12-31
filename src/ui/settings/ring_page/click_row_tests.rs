//! The click with keys held: its switch, the keys and the button it shows and
//! the warning on a click programs use, over a real settings file: written,
//! undone, reset with the page, and locked by config.ini.

// -- Crate Imports --
use super::sample_tests::Desk;
use crate::locale::Catalog;
use crate::config::{MouseClick, reload_config_file, reset_operations};
use crate::ui::settings::pages::Page;
use crate::ui::settings::row_rule::reason;
use crate::ui::settings::ring_page::ClickRow;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::search::search_rows;
use crate::ui::settings::target::Target;
use crate::ui::start::{StartKey, StartKeyEvent};

/// One item.
const ONE: &str = "[ring_item.a]\nslot = 1\ntarget = builtin:lock\n";

const SWITCH: Target = Target::Toggle(RowId::RingClick(ClickRow::Switch));
const CTRL: Target = Target::Segment(RowId::RingClick(ClickRow::Keys), 0);
const ALT: Target = Target::Segment(RowId::RingClick(ClickRow::Keys), 1);
const LEFT: Target = Target::Segment(RowId::RingClick(ClickRow::Button), 0);

fn act(desk: &mut Desk, target: Target) {
    let outcome = desk.view.activate(target, std::time::Instant::now());
    desk.act(outcome);
    desk.draw();
}

fn written(desk: &Desk) -> Option<String> {
    desk.file().into_iter().find(|line| line.starts_with("mouse_click"))
}

fn shows(desk: &Desk, target: Target) -> bool {
    desk.view.hits.iter().any(|(_, hit)| *hit == target)
}

fn warned(desk: &Desk) -> bool {
    reason(&desk.view.model, Page::QuickRing, 0, RowId::RingClick(ClickRow::Button)).is_some()
}

#[test]
fn the_click_switches_on_as_alt_and_the_right_button_and_takes_keys_and_a_button() {
    let mut desk = Desk::new(ONE);
    desk.view.pending_row = Some(RowId::RingClick(ClickRow::Switch));
    desk.draw();
    assert!(shows(&desk, SWITCH) && !shows(&desk, CTRL) && !shows(&desk, LEFT), "off, there is nothing to choose");
    act(&mut desk, SWITCH);
    assert_eq!(written(&desk).as_deref(), Some("mouse_click = alt+right"));
    assert!(shows(&desk, CTRL) && shows(&desk, ALT) && shows(&desk, LEFT) && !warned(&desk));
    act(&mut desk, ALT);
    assert_eq!(written(&desk).as_deref(), Some("mouse_click = alt+right"), "the last key stays");
    desk.view.focus = Some(ALT);
    desk.key(StartKey::Left);
    assert_eq!((desk.view.focus, written(&desk).as_deref()), (Some(CTRL), Some("mouse_click = alt+right")), "arrows only move");
    let pressed = desk.view.on_key(StartKeyEvent::Character(' '), std::time::Instant::now());
    desk.act(pressed);
    desk.draw();
    assert_eq!(written(&desk).as_deref(), Some("mouse_click = ctrl+alt+right"), "Space switches");
    desk.key(StartKey::Undo);
    act(&mut desk, CTRL);
    act(&mut desk, ALT);
    act(&mut desk, LEFT);
    assert_eq!(written(&desk).as_deref(), Some("mouse_click = ctrl+left"));
    assert!(warned(&desk), "programs select several items with it");
    desk.key(StartKey::Undo);
    assert_eq!(written(&desk).as_deref(), Some("mouse_click = ctrl+right"));
    let reset: Vec<_> = Page::QuickRing.keys().into_iter().flat_map(reset_operations).collect();
    let after = desk.store.with_operations(&reset).expect("applies").0;
    assert!(!after.line_texts().iter().any(|line| line.starts_with("mouse_click")), "off again with the page");
    act(&mut desk, SWITCH);
    assert_eq!(desk.view.model.settings.ring.mouse_click, MouseClick::Off);
}

#[test]
fn config_ini_locks_the_click() {
    let config = reload_config_file(Some(b"[quick_ring]\nmouse_click = shift+middle\n")).expect("read");
    let mut desk = Desk::with_config(ONE, config);
    desk.view.pending_row = Some(RowId::RingClick(ClickRow::Switch));
    desk.draw();
    assert!(!shows(&desk, SWITCH) && !shows(&desk, CTRL));
    assert!(shows(&desk, Target::LockOpen(RowId::RingClick(ClickRow::Switch))));
}

#[test]
fn search_finds_the_click_by_what_a_person_types() {
    for (query, tag) in [("mouse click", "en"), ("alt click", "en"), ("clic de souris", "fr"), ("ctrl", "en"), ("alt", "en"), ("shift", "en"), ("ctrl", "fr"), ("alt", "fr"), ("shift", "fr")] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let found = search_rows(query, catalog).iter().any(|hit| match query {
            "ctrl" | "alt" | "shift" => hit.spec.id == RowId::RingClick(ClickRow::Keys),
            _ => matches!(hit.spec.id, RowId::RingClick(_)),
        });
        assert!(found, "{tag} {query:?}");
    }
}
