//! The welcome's choice about Win+V: ticked until the person set it, carried
//! by the yes alone, and reached by the keyboard and by the whole line.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::acts::BoardAct;
use super::acts_tests::middle;
use super::board_harness::sample_welcome;
use super::panel_tests::{BARE, SHIFT, enter, fit, panel, press, typed};
use super::{BoardPanel, WinVOffer};
use crate::config::BarStyle;
use crate::locale::{Catalog, offered_languages};
use crate::render::{LogicalPoint, LogicalSize, RenderDevice, TextStyle};
use crate::ui::copy::BOARD_WELCOME_WIN_V;
use crate::ui::settings_copy::{WIN_V_INSTEAD, WORKS_WHILE_REPLACING, WORKS_WITH_WIN_SHORTCUTS};
use crate::ui::start::StartKey;
use crate::ui::status::{PanelAction, PanelPointer};
use crate::ui::win_v_needs;

fn offered(offer: WinVOffer) -> BoardPanel {
    let mut panel = sample_welcome(BarStyle::Premium, Catalog::english());
    panel.offer_win_v(Some(offer));
    fit(&mut panel);
    panel
}

fn yes(win_v: bool) -> Option<PanelAction> {
    Some(PanelAction::StartKeeping { win_v: Some(win_v) })
}

fn click(panel: &mut BoardPanel, at: LogicalPoint) -> Option<PanelAction> {
    panel.on_pointer(PanelPointer::Pressed(at));
    panel.on_pointer(PanelPointer::Released(at)).action
}

#[test]
fn it_is_ticked_until_the_person_set_it_and_the_yes_carries_it() {
    for (chosen, ticked) in [(None, true), (Some(true), true), (Some(false), false)] {
        let mut panel = offered(WinVOffer { chosen, waits: None });
        assert_eq!(enter(&mut panel, BARE), yes(ticked), "{chosen:?}");
        let [not_now, start] = panel.welcome_buttons().map(|place| middle(&panel, place));
        assert_eq!(click(&mut panel, start), yes(ticked), "{chosen:?}");
        assert_eq!(click(&mut panel, not_now), Some(PanelAction::Board(BoardAct::NotNow)), "which says nothing of it");
    }
}

#[test]
fn the_keyboard_goes_through_all_three_and_enter_still_says_yes() {
    let mut panel = offered(WinVOffer::default());
    typed(&mut panel, " ");
    assert_eq!(enter(&mut panel, BARE), yes(true), "the keyboard starts on the button, where Space turns nothing");
    press(&mut panel, StartKey::Tab, BARE);
    typed(&mut panel, " ");
    assert_eq!(enter(&mut panel, BARE), yes(false));
    typed(&mut panel, " ");
    assert_eq!(enter(&mut panel, BARE), yes(true));
    press(&mut panel, StartKey::Tab, BARE);
    assert_eq!(enter(&mut panel, BARE), Some(PanelAction::Board(BoardAct::NotNow)));
    press(&mut panel, StartKey::Tab, SHIFT);
    assert!(panel.is_on_win_v(), "back again");
    press(&mut panel, StartKey::Tab, SHIFT);
    assert!(!panel.is_on_win_v());
    assert_eq!(enter(&mut panel, BARE), yes(true));
}

#[test]
fn the_whole_line_turns_it_and_a_press_meant_for_the_list_before_does_not() {
    let mut panel = offered(WinVOffer::default());
    let (row, origin) = (panel.win_v_row().expect("offered"), panel.origin());
    for (count, (x, y)) in [(row.left + 1.0, row.top + 1.0), (row.right - 2.0, row.bottom - 2.0)].into_iter().enumerate() {
        assert_eq!(click(&mut panel, LogicalPoint { x: origin.x + x, y: origin.y + y }), None);
        assert_eq!(enter(&mut panel, BARE), yes(count % 2 == 1));
    }

    let mut panel = super::panel_tests::panel();
    panel.set_double_click(Duration::from_secs(120));
    panel.show_welcome();
    panel.offer_win_v(Some(WinVOffer::default()));
    fit(&mut panel);
    let at = middle(&panel, panel.win_v_row().expect("offered"));
    click(&mut panel, at);
    panel.acts.welcome = None;
    assert_eq!(enter(&mut panel, BARE), yes(true), "still ticked");
}

#[test]
fn while_it_cannot_work_it_says_when_it_will_and_its_tick_stays() {
    let needs = [(false, false), (false, true), (true, false), (true, true)].map(|(replaces, shortcuts)| win_v_needs(replaces, shortcuts));
    assert_eq!(needs, [Some(WORKS_WHILE_REPLACING), Some(WORKS_WHILE_REPLACING), Some(WORKS_WITH_WIN_SHORTCUTS), None]);
    let mut panel = offered(WinVOffer::default());
    assert_eq!(panel.win_v_help(), Some(WIN_V_INSTEAD));
    press(&mut panel, StartKey::Tab, BARE);
    typed(&mut panel, " ");
    for waits in needs {
        let changed = panel.offer_win_v(Some(WinVOffer { chosen: None, waits }));
        assert!(changed || waits == Some(WORKS_WHILE_REPLACING));
        assert_eq!(panel.win_v_help(), Some(waits.unwrap_or(WIN_V_INSTEAD)));
        assert_eq!(enter(&mut panel, BARE), yes(false), "{waits:?}");
    }
    panel.offer_win_v(Some(WinVOffer { chosen: Some(true), waits: None }));
    assert_eq!(enter(&mut panel, BARE), yes(true), "chosen elsewhere meanwhile");
    assert!(panel.offer_win_v(None) && panel.win_v_row().is_none() && !panel.is_on_win_v());
    assert_eq!(enter(&mut panel, BARE), Some(PanelAction::StartKeeping { win_v: None }));
}

/// The least height is a 1366 by 768 screen's at 200 %, under a bar.
#[test]
fn it_fits_between_the_words_and_the_buttons_in_every_language_and_height() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for (width, height) in [(1366.0, 720.0), (910.0, 440.0), (683.0, 320.0)] {
            for style in [BarStyle::Premium, BarStyle::Console] {
                let mut panel = sample_welcome(style, catalog);
                panel.offer_win_v(Some(WinVOffer::default()));
                panel.fit_within(LogicalSize { width, height });
                panel.fit_text(&|text, style| context.measure_text(text, style).width);
                let row = panel.win_v_row().expect("offered");
                assert!(row.bottom + 8.0 <= panel.welcome_buttons()[0].top, "{tag} {width}x{height}: {row:?}");
                let room = row.width() - 24.0;
                assert!(context.measure_text(catalog.text(BOARD_WELCOME_WIN_V), TextStyle::Body).width * 1.3 <= room, "{tag}");
                for help in [WIN_V_INSTEAD, WORKS_WHILE_REPLACING, WORKS_WITH_WIN_SHORTCUTS] {
                    assert!(context.measure_text(catalog.text(help), TextStyle::Caption).width <= room, "{tag}: {}", catalog.text(help));
                }
            }
        }
    }
    assert!(panel().win_v_row().is_none(), "the list has none");
}
