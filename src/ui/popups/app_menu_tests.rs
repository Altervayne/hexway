//! The menu of the window a top bar names: its rows by the window's state,
//! the keys and the pointer on them, a refresh that keeps the mark, and every
//! row with its shortcut inside the menu in every language.

// -- Crate Imports --
use super::app_menu::{AppMenuFacts, OtherScreen, Side, WindowAct, WindowBar, app_menu_rows};
use super::flyout::{FlyoutKind, WindowFlyout};
use super::flyout_events::{FlyoutChoice, FlyoutKey, FlyoutPointer};
use super::flyout_fit::MENU_WIDEST;
use super::menu_action::MenuAction;
use super::rows::{FlyoutRow, PADDING};
use crate::config::BarStyle;
use crate::locale::{Catalog, offered_languages};
use crate::render::{LogicalPoint, RenderDevice, TextStyle};

fn window() -> AppMenuFacts {
    AppMenuFacts { maximized: false, can_minimize: true, can_maximize: true, can_size: true, barred: None, others: vec![SECOND] }
}

const SECOND: OtherScreen = OtherScreen { number: 2, toward: Some(Side::Right) };
const TO_SECOND: WindowAct = WindowAct::MoveTo { offered: 0, toward: Some(Side::Right) };

fn menu_of(facts: &AppMenuFacts, catalog: &'static Catalog) -> WindowFlyout {
    WindowFlyout::new(FlyoutKind::AppMenu, app_menu_rows(facts, catalog), BarStyle::Premium, None, catalog).without_mark()
}

/// Each row that can act, then each that cannot.
fn split(facts: &AppMenuFacts) -> (Vec<WindowAct>, Vec<WindowAct>) {
    let mut sides = (Vec::new(), Vec::new());
    for row in app_menu_rows(facts, Catalog::english()) {
        if let FlyoutRow::Action { action: MenuAction::Window(act), note, .. } = &row {
            assert_eq!(row.is_selectable(), note.is_none());
            assert!(note.as_ref().is_none_or(String::is_empty), "nothing is written under a row");
            if note.is_none() { &mut sides.0 } else { &mut sides.1 }.push(*act);
        }
    }
    sides
}

#[test]
fn each_state_of_the_window_leaves_the_rows_that_can_act() {
    use WindowAct::{Close, Maximize, Minimize, Restore, Snap};
    let (left, right) = (Snap(Side::Left), Snap(Side::Right));
    assert_eq!(split(&window()), (vec![Minimize, Maximize, left, right, TO_SECOND, Close], vec![Restore]));
    let maximized = AppMenuFacts { maximized: true, ..window() };
    assert_eq!(split(&maximized), (vec![Restore, Minimize, left, right, TO_SECOND, Close], vec![Maximize]));
    let fixed = AppMenuFacts { can_maximize: false, can_size: false, ..window() };
    assert_eq!(split(&fixed), (vec![Minimize, TO_SECOND, Close], vec![Restore, Maximize, left, right]));
    let bare = AppMenuFacts { others: Vec::new(), ..AppMenuFacts::default() };
    assert_eq!(split(&bare), (vec![Close], vec![Restore, Minimize, Maximize, left, right]), "one screen: no move at all");
    let hung = AppMenuFacts { barred: Some(WindowBar::NotResponding), ..window() };
    assert_eq!(split(&hung).0, [Minimize, Close], "both wait in its queue");
    let elevated = AppMenuFacts { barred: Some(WindowBar::Administrator), ..window() };
    assert_eq!(split(&elevated).0, [Minimize, Close], "Windows may let both through");
    let refused = AppMenuFacts { barred: Some(WindowBar::Refused), ..window() };
    assert!(split(&refused).0.is_empty());
}

#[test]
fn a_window_that_cannot_be_asked_says_why_once_above_the_rows() {
    let administrator = "Runs as administrator";
    for (barred, words) in [(WindowBar::Refused, administrator), (WindowBar::Administrator, administrator), (WindowBar::NotResponding, "Not responding")] {
        let rows = app_menu_rows(&AppMenuFacts { barred: Some(barred), ..window() }, Catalog::english());
        assert_eq!(rows[0], FlyoutRow::Note { text: words.to_owned() });
        assert_eq!(rows.iter().filter(|row| matches!(row, FlyoutRow::Note { .. })).count(), 1);
    }
    assert!(!app_menu_rows(&window(), Catalog::english()).iter().any(|row| matches!(row, FlyoutRow::Note { .. })));
}

#[test]
fn each_other_screen_has_a_row_and_lines_part_the_three_groups() {
    let three = AppMenuFacts { others: vec![OtherScreen { number: 1, toward: None }, OtherScreen { number: 3, toward: None }], ..window() };
    let rows = app_menu_rows(&three, Catalog::english());
    let read: Vec<(&str, bool)> = rows
        .iter()
        .filter_map(|row| match row {
            FlyoutRow::Action { label, separated, .. } => Some((label.as_str(), *separated)),
            _ => None,
        })
        .collect();
    assert_eq!(
        read,
        [
            ("Restore", false),
            ("Minimize", false),
            ("Maximize", false),
            ("Snap to the left half", true),
            ("Snap to the right half", false),
            ("Move to screen 1", false),
            ("Move to screen 3", false),
            ("Close window", true),
        ]
    );
}

#[test]
fn the_shortcuts_are_windows_own_in_the_keycaps_words() {
    let english = Catalog::english();
    let french = Catalog::bundled("fr").expect("bundled");
    let said = |act: WindowAct, catalog| act.shortcut(catalog);
    assert_eq!(said(WindowAct::Snap(Side::Left), english).as_deref(), Some("Win+Left"));
    assert_eq!(said(TO_SECOND, english).as_deref(), Some("Win+Shift+Right"));
    assert_eq!(said(WindowAct::Close, english).as_deref(), Some("Alt+F4"));
    assert_eq!(said(TO_SECOND, french).as_deref(), Some("Win+Maj+Droite"));
    for none in [WindowAct::Restore, WindowAct::Minimize, WindowAct::Maximize, WindowAct::MoveTo { offered: 1, toward: None }] {
        assert_eq!(said(none, english), None, "{none:?}");
    }
}

#[test]
fn the_keys_step_over_what_cannot_act_and_choose_the_marked_row() {
    let mut menu = menu_of(&window(), Catalog::english());
    assert!(menu.on_key(FlyoutKey::Enter { repeat: false }).choice.is_none(), "nothing is marked yet");
    menu.on_key(FlyoutKey::EnterReleased);
    menu.on_key(FlyoutKey::Down);
    let chosen = |menu: &mut WindowFlyout| menu.on_key(FlyoutKey::Enter { repeat: false }).choice;
    assert_eq!(chosen(&mut menu), Some(FlyoutChoice::Action(MenuAction::Window(WindowAct::Minimize))), "past Restore");
    menu.on_key(FlyoutKey::EnterReleased);
    menu.on_key(FlyoutKey::Up);
    assert_eq!(chosen(&mut menu), Some(FlyoutChoice::Action(MenuAction::Window(WindowAct::Minimize))), "nothing above it can act");
    menu.on_key(FlyoutKey::EnterReleased);
    menu.on_key(FlyoutKey::End);
    assert_eq!(chosen(&mut menu), Some(FlyoutChoice::Action(MenuAction::Window(WindowAct::Close))), "the last row");
    assert!(menu.on_key(FlyoutKey::Escape).dismiss);
}

#[test]
fn a_row_that_cannot_act_takes_no_click_and_is_no_taller() {
    let mut menu = menu_of(&window(), Catalog::english());
    let boxes = menu.boxes();
    assert!(boxes.iter().all(|(_, row)| row.height() == 28.0), "{boxes:?}");
    let mut click = |index: usize| {
        let row = boxes[index].1;
        let at = LogicalPoint { x: row.left + 40.0, y: (row.top + row.bottom) / 2.0 };
        menu.on_pointer(FlyoutPointer::Pressed(at));
        menu.on_pointer(FlyoutPointer::Released(at)).choice
    };
    assert_eq!(click(0), None);
    assert_eq!(click(2), Some(FlyoutChoice::Action(MenuAction::Window(WindowAct::Maximize))));
}

#[test]
fn rows_that_change_while_it_is_open_keep_the_mark_or_none() {
    let english = Catalog::english();
    let maximized = app_menu_rows(&AppMenuFacts { maximized: true, ..window() }, english);
    let mut menu = menu_of(&window(), english);
    menu.renew_rows(maximized.clone());
    assert_eq!(menu.selected, None);
    menu.on_key(FlyoutKey::End);
    let hung = app_menu_rows(&AppMenuFacts { barred: Some(WindowBar::NotResponding), ..window() }, english);
    menu.renew_rows(hung);
    let marked = menu.selected.and_then(|index| menu.rows().get(index).cloned());
    assert!(matches!(marked, Some(FlyoutRow::Action { action: MenuAction::Window(WindowAct::Close), .. })), "{marked:?}");
}

#[test]
fn every_row_fits_beside_its_shortcut_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let measure = |text: &str, style| context.measure_text(text, style).width;
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for barred in [None, Some(WindowBar::Administrator), Some(WindowBar::NotResponding)] {
            let mut menu = menu_of(&AppMenuFacts { barred, others: vec![OtherScreen { number: 12, ..SECOND }], ..window() }, catalog);
            menu.fit_text(&measure);
            let width = menu.fitted.width;
            assert!(width <= MENU_WIDEST);
            for row in menu.rows() {
                let (needs, inset) = match row {
                    FlyoutRow::Action { action, label, .. } => (measure(label, TextStyle::Body) + menu.shortcut_room(*action, &measure), menu.label_inset()),
                    FlyoutRow::Note { text } => (measure(text, TextStyle::Caption), 8.0),
                    _ => continue,
                };
                assert!(needs + inset + PADDING * 2.0 + 8.0 <= width, "{tag} {row:?}: needs {needs} of {width}");
            }
        }
    }
}
