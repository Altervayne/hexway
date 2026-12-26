//! The lines of an app's own menus: the tick, the shortcut and the dimmed
//! line, which way the arrows leave a menu, its levels, and the submenu that
//! follows its row when the menu is read again.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::app_menu_lines::{AppLine, MenuWalk};
use super::flyout::{FlyoutKind, WindowFlyout};
use super::flyout_events::{FlyoutChoice, FlyoutKey};
use super::flyout_submenu::{HoverAt, HoverStep, hover_step};
use super::menu_action::MenuAction;
use super::rows::FlyoutRow;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::{LogicalPoint, TextStyle};
use crate::ui::copy::Access;
use crate::ui::start::{StartKey, StartModifiers};

const PLAIN: StartModifiers = StartModifiers { shift: false, control: false, alt: false };
const LEFT: FlyoutKey = FlyoutKey::Field { key: StartKey::Left, modifiers: PLAIN };
const RIGHT: FlyoutKey = FlyoutKey::Field { key: StartKey::Right, modifiers: PLAIN };

fn row(action: MenuAction, label: &str, enabled: bool) -> FlyoutRow {
    let access = label.chars().next().map(|letter| Access { letter, at: Some(0) });
    FlyoutRow::Action { action, label: label.to_owned(), note: (!enabled).then(String::new), separated: false, confirm: None, access }
}

/// Open, a submenu, a dimmed line, a second submenu, and Wrap.
fn rows() -> Vec<FlyoutRow> {
    vec![
        row(MenuAction::AppLine(0), "Open", true),
        row(MenuAction::AppSubmenu(1), "Recent", true),
        row(MenuAction::AppLine(2), "Save", false),
        row(MenuAction::AppSubmenu(3), "Encoding", true),
        row(MenuAction::AppLine(4), "Wrap", true),
    ]
}

fn lines() -> Rc<Vec<AppLine>> {
    let shortcut = |text: &str| AppLine { shortcut: Some(text.to_owned()), ticked: false };
    Rc::new(vec![shortcut("Ctrl+O"), AppLine::default(), shortcut("Ctrl+S"), AppLine::default(), AppLine { ticked: true, ..shortcut("Alt+Z") }])
}

pub(super) fn menu() -> WindowFlyout {
    let mut menu = WindowFlyout::new(FlyoutKind::AppMenu, rows(), BarStyle::Premium, None, Catalog::english()).without_mark();
    assert!(menu.set_app_lines(&lines()) && !menu.set_app_lines(&lines()));
    menu.fit_text(&|text, _: TextStyle| text.chars().count() as f32 * 7.0);
    menu
}

fn middle_of(menu: &WindowFlyout, action: MenuAction) -> LogicalPoint {
    let rect = menu.row_rect(action).expect("shown");
    LogicalPoint { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 }
}

#[test]
fn a_menu_is_as_wide_as_its_longest_label_with_its_shortcut() {
    let width = |shortcut: &str| {
        let mut menu = menu();
        let mut lines = (*lines()).clone();
        lines[0].shortcut = Some(shortcut.to_owned());
        menu.set_app_lines(&Rc::new(lines));
        menu.fit_text(&|text, _| text.chars().count() as f32 * 7.0);
        menu.size().width
    };
    assert!(width("Ctrl+Shift+Alt+Num Page Down") > width("Ctrl+O"));
}

#[test]
fn left_and_right_leave_for_the_menu_beside_but_right_opens_a_submenu_first() {
    let mut menu = menu();
    assert_eq!((menu.walk_of(LEFT), menu.walk_of(RIGHT)), (Some(MenuWalk::Previous), Some(MenuWalk::Next)));
    assert_eq!(menu.walk_of(FlyoutKey::Down), None);
    menu.on_key(FlyoutKey::Down);
    assert_eq!(menu.walk_of(RIGHT), Some(MenuWalk::Next), "a line that opens nothing");
    menu.on_key(FlyoutKey::Down);
    assert_eq!(menu.walk_of(RIGHT), None);
    let opened = menu.on_key(RIGHT);
    assert_eq!(opened.choice, Some(FlyoutChoice::Action(MenuAction::AppSubmenu(1))));
    menu.open_child(vec![row(MenuAction::AppSubmenu(5), "More", true), row(MenuAction::AppLine(6), "One", true)], 1, true);
    assert_eq!((menu.walk_of(LEFT), menu.walk_of(RIGHT)), (None, None), "left closes the submenu, right goes into its row");
    assert_eq!(menu.on_key(RIGHT).choice, Some(FlyoutChoice::Action(MenuAction::AppSubmenu(5))));
    menu.on_key(FlyoutKey::Down);
    assert_eq!(menu.walk_of(RIGHT), Some(MenuWalk::Next));
    menu.on_key(LEFT);
    assert!(menu.child().is_none() && menu.marked() == Some(1));
}

#[test]
fn a_deeper_level_takes_the_submenu_s_place_and_left_or_escape_bring_it_back() {
    for back in [LEFT, FlyoutKey::Escape] {
        let mut menu = menu();
        menu.open_child(vec![row(MenuAction::AppSubmenu(5), "More", true)], 1, false);
        let child = menu.child_mut().expect("open");
        child.show_level(vec![row(MenuAction::AppLine(6), "One", true), row(MenuAction::LevelBack, "Back", true)], true);
        assert_eq!((child.depth(), child.marked()), (1, Some(0)));
        assert!(!menu.on_key(back).dismiss);
        assert_eq!(menu.child().map(WindowFlyout::depth), Some(0));
        assert!(!menu.on_key(back).dismiss && menu.child().is_none());
    }
    assert!(menu().on_key(FlyoutKey::Escape).dismiss);
}

#[test]
fn a_letter_chooses_a_line_and_never_a_dimmed_one() {
    let mut menu = menu();
    assert_eq!(menu.on_key(FlyoutKey::Character('w')).choice, Some(FlyoutChoice::Action(MenuAction::AppLine(4))));
    assert_eq!(menu.on_key(FlyoutKey::Character('e')).choice, Some(FlyoutChoice::Action(MenuAction::AppSubmenu(3))));
    assert_eq!(menu.on_key(FlyoutKey::Character('s')).choice, None);
}

#[test]
fn a_rest_on_another_opener_opens_its_submenu_in_place_of_the_open_one() {
    let mut menu = menu();
    let (first, second) = (middle_of(&menu, MenuAction::AppSubmenu(1)), middle_of(&menu, MenuAction::AppSubmenu(3)));
    assert_eq!(menu.hover_at(second), HoverAt::Opener);
    menu.open_child(rows(), 1, false);
    assert_eq!((menu.hover_at(first), menu.hover_at(second)), (HoverAt::Opener, HoverAt::OtherOpener));
    assert_eq!(hover_step(true, HoverAt::OtherOpener), HoverStep::Open);
    assert_eq!(menu.hover_at(middle_of(&menu, MenuAction::AppLine(0))), HoverAt::OtherRow);
}

#[test]
fn a_menu_read_again_keeps_its_submenu_on_its_own_row_or_closes_it() {
    let mut menu = menu();
    menu.open_child(rows(), 1, false);
    let mut fresh = rows();
    fresh.insert(0, row(MenuAction::AppLine(7), "New", true));
    menu.renew_rows(fresh);
    assert_eq!(menu.opener(), Some(2));
    menu.renew_rows(vec![row(MenuAction::AppLine(0), "Open", true)]);
    assert!(menu.child().is_none() && menu.opener().is_none());
}
