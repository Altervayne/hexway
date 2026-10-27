//! The hidden icons' face under the pointer and the keys: a press and a
//! release on one icon hand it up with its click or its menu, the face
//! staying; the foot opens the tray's settings; the arrows
//! move the focus; Enter and the menu key act on the focused icon; typing
//! finds an icon by its tooltip or its name; the face grows to show every
//! icon and holds its height under a filter; and the wheel scrolls only past
//! the screen's room.

// -- Crate Imports --
use super::TrayPanel;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::LogicalPoint;
use crate::tray::TrayGesture;
use crate::ui::bar::TrayCellShown;
use crate::ui::copy::ShownText;
use crate::ui::status::panel_input::{PanelAction, PanelKey, PanelOutcome, PanelPointer};

fn cell(id: u64, tip: &str) -> TrayCellShown {
    TrayCellShown { id, picture: Some(id), tip: vec![ShownText::clean(tip)], ..TrayCellShown::default() }
}

fn face(keyboard: bool) -> TrayPanel {
    let on_bar = vec![cell(1, "Chat"), cell(2, "Volume mixer")];
    let hidden = vec![cell(3, "VPN connected"), cell(4, "Sync"), cell(5, "Updates")];
    TrayPanel::new((on_bar, hidden), keyboard, 0, Catalog::english(), BarStyle::Premium)
}

fn centre(panel: &TrayPanel, id: u64) -> LogicalPoint {
    let (_, rect) = panel.cells_in_view().into_iter().find(|(shown, _)| *shown == id).expect("in view");
    LogicalPoint { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 }
}

fn asked(outcome: PanelOutcome) -> Option<PanelAction> {
    outcome.dismiss.then_some(outcome.action).flatten()
}

/// What an outcome asks while the face stays open.
fn asked_open(outcome: PanelOutcome) -> Option<PanelAction> {
    (!outcome.dismiss).then_some(outcome.action).flatten()
}

#[test]
fn a_click_on_a_hidden_icon_hands_it_up_with_the_face_open_and_a_slip_off_it_does_nothing() {
    let mut panel = face(false);
    let at = centre(&panel, 4);
    for _ in 0..2 {
        panel.on_pointer(PanelPointer::Pressed(at));
        let outcome = panel.on_pointer(PanelPointer::Released(at));
        let click = Some(PanelAction::TrayGesture { id: 4, gesture: TrayGesture::Click });
        assert_eq!(asked_open(outcome), click, "the face stays, so a second click reaches the icon");
    }
    let mut slipped = face(false);
    slipped.on_pointer(PanelPointer::Pressed(centre(&slipped, 4)));
    let other = centre(&slipped, 5);
    assert_eq!(asked(slipped.on_pointer(PanelPointer::Released(other))), None, "a release on another icon");
    assert!(face(false).cells_in_view().iter().all(|(id, _)| *id >= 3), "a click face shows the hidden icons only");
}

#[test]
fn a_right_click_opens_the_app_s_menu_with_the_face_open_and_the_foot_opens_the_settings() {
    let mut panel = face(false);
    let at = centre(&panel, 3);
    assert!(!panel.on_secondary(at, false).dismiss);
    let outcome = panel.on_secondary(at, true);
    assert_eq!(asked_open(outcome), Some(PanelAction::TrayGesture { id: 3, gesture: TrayGesture::ContextClick }));
    let mut footed = face(false);
    let foot = footed.foot();
    let middle = LogicalPoint { x: (foot.left + foot.right) / 2.0, y: (foot.top + foot.bottom) / 2.0 };
    footed.on_pointer(PanelPointer::Pressed(middle));
    assert_eq!(asked(footed.on_pointer(PanelPointer::Released(middle))), Some(PanelAction::OpenTraySettings));
}

#[test]
fn from_the_keyboard_the_focus_moves_and_enter_and_the_menu_key_act_on_it() {
    let mut panel = face(true);
    assert_eq!(asked(panel.on_key(PanelKey::Enter)), Some(PanelAction::TrayGesture { id: 1, gesture: TrayGesture::KeySelect }));
    let mut moved = face(true);
    moved.on_key(PanelKey::Right);
    moved.on_key(PanelKey::Right);
    assert_eq!(asked_open(moved.on_menu_key()), Some(PanelAction::TrayGesture { id: 3, gesture: TrayGesture::KeyMenu }));
    moved.on_key(PanelKey::End);
    assert_eq!(asked(moved.on_key(PanelKey::Space)), Some(PanelAction::TrayGesture { id: 5, gesture: TrayGesture::KeySelect }));
    moved.on_key(PanelKey::Home);
    moved.on_key(PanelKey::Left);
    assert_eq!(asked(moved.on_key(PanelKey::Enter)), Some(PanelAction::TrayGesture { id: 1, gesture: TrayGesture::KeySelect }), "held at the first");
    let closed = face(true).on_key(PanelKey::Escape);
    assert!(closed.dismiss && closed.action.is_none());
}

#[test]
fn typing_finds_an_icon_by_its_tooltip_and_backspace_takes_it_back() {
    let mut panel = face(true);
    panel.on_typed(Some('v'));
    panel.on_typed(Some('P'));
    assert_eq!(asked(panel.on_key(PanelKey::Enter)), Some(PanelAction::TrayGesture { id: 3, gesture: TrayGesture::KeySelect }));
    let mut cleared = face(true);
    cleared.on_typed(Some('x'));
    cleared.on_typed(Some('z'));
    assert_eq!(asked(cleared.on_key(PanelKey::Enter)), None, "nothing matches: nothing to select");
    cleared.on_typed(None);
    cleared.on_typed(None);
    assert_eq!(asked(cleared.on_key(PanelKey::Enter)), Some(PanelAction::TrayGesture { id: 1, gesture: TrayGesture::KeySelect }));
    let mut clicked = face(false);
    assert!(!clicked.on_typed(Some('v')).redraw, "a face the chevron opened has no filter");
}

#[test]
fn typing_finds_one_of_windows_own_icons_by_its_fixed_name() {
    let volume = TrayCellShown { name: "Volume (Windows)".to_owned(), ..cell(6, "Speakers: 52%") };
    let mut panel = TrayPanel::new((vec![cell(1, "Chat")], vec![volume]), true, 0, Catalog::english(), BarStyle::Premium);
    for character in "windows".chars() {
        panel.on_typed(Some(character));
    }
    assert_eq!(asked(panel.on_key(PanelKey::Enter)), Some(PanelAction::TrayGesture { id: 6, gesture: TrayGesture::KeySelect }));
}

const NOTCH: PanelPointer = PanelPointer::Wheel { position: LogicalPoint { x: 0.0, y: 0.0 }, delta: -120 };

fn twenty() -> TrayPanel {
    let many: Vec<TrayCellShown> = (10..30).map(|id| cell(id, "Icon")).collect();
    TrayPanel::new((Vec::new(), many), false, 0, Catalog::english(), BarStyle::Premium)
}

#[test]
fn the_face_grows_to_show_every_icon_and_the_wheel_has_nothing_to_scroll() {
    let mut long = twenty();
    long.fit_height(1000.0);
    assert_eq!(long.cells_in_view().len(), 20, "five rows, all in view");
    let across = long.frame().margins_across();
    assert_eq!(long.size().height, across + 8.0 + 5.0 * 44.0 + 36.0);
    assert!(!long.on_pointer(NOTCH).redraw);
    let mut short = face(false);
    short.fit_height(1000.0);
    assert!(!short.on_pointer(NOTCH).redraw);
}

#[test]
fn a_filter_never_shrinks_the_open_face() {
    let mut panel = TrayPanel::new((Vec::new(), (10..30).map(|id| cell(id, "Icon")).collect()), true, 0, Catalog::english(), BarStyle::Premium);
    panel.fit_height(1000.0);
    let opened = panel.size();
    panel.on_typed(Some('x'));
    panel.fit_height(1000.0);
    assert_eq!(panel.size(), opened, "it holds the height it opened at");
    let foot = panel.foot();
    panel.on_typed(None);
    panel.fit_height(1000.0);
    assert_eq!(panel.foot(), foot, "the foot stays put under the pointer");
}

#[test]
fn the_wheel_scrolls_only_rows_past_the_screen_s_room() {
    let mut long = twenty();
    // Room for four rows of cells and no more.
    long.fit_height(long.frame().margins_across() + 8.0 + 4.0 * 44.0 + 36.0);
    assert_eq!(long.size().height, long.frame().margins_across() + 220.0, "held at the screen's room");
    let first = long.cells_in_view().first().map(|(id, _)| *id);
    assert_eq!(first, Some(10));
    assert!(long.on_pointer(NOTCH).redraw);
    assert_eq!(long.cells_in_view().first().map(|(id, _)| *id), Some(14), "one row a notch");
    for _ in 0..10 {
        long.on_pointer(NOTCH);
    }
    assert_eq!(long.cells_in_view().len(), 16, "never past the last full view");
    assert_eq!(long.cells_in_view().last().map(|(id, _)| *id), Some(29));
}

#[test]
fn new_cells_keep_the_focus_on_its_icon_and_an_unchanged_tray_draws_nothing_new() {
    let mut panel = face(true);
    panel.on_key(PanelKey::Right);
    assert!(!panel.set_cells((vec![cell(1, "Chat"), cell(2, "Volume mixer")], vec![cell(3, "VPN connected"), cell(4, "Sync"), cell(5, "Updates")]), 0));
    assert!(panel.set_cells((vec![cell(9, "New"), cell(1, "Chat"), cell(2, "Volume mixer")], Vec::new()), 0));
    assert_eq!(asked(panel.on_key(PanelKey::Enter)), Some(PanelAction::TrayGesture { id: 2, gesture: TrayGesture::KeySelect }));
    assert!(panel.focus_on(9));
    assert!(!panel.focus_on(77));
}
