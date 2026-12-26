//! What the panel draws: nothing an item holds while it is hidden, and why
//! a list is empty.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::board_harness::{CLOCK, LINK, TEXT, item, sample_panel};
use super::panel_tests::{BARE, CONTROL, enter, pasted, press, typed};
use super::{BoardPanel, BoardPhase, BoardPreview};
use crate::config::{BarStyle, PanelFilter};
use crate::hexboard::{Item, Kind, Listed};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LogicalSize, RenderDevice, texts_of};
use crate::ui::copy::{BOARD_LATE, BOARD_PRESENTING, BOARD_WELCOME};
use crate::ui::glass_frame_tests::Frame;
use crate::ui::start::{StartKey, StartKeyEvent};

fn words_of(device: &RenderDevice, panel: &mut BoardPanel) -> Vec<String> {
    let context = device.text_core().measure_context();
    panel.fit_within(LogicalSize { width: 2000.0, height: 2000.0 });
    panel.fit_text(&|text, style| context.measure_text(text, style).width);
    let (_, written) = texts_of(|| Frame::of(device, &mut panel.painter(&Palette::CORRIDOR), panel.size(), 96));
    written.into_iter().map(|text| text.text).collect()
}

#[test]
fn nothing_an_item_holds_is_drawn_while_it_is_hidden() {
    let device = RenderDevice::new().expect("a render device");
    let holds = |words: &[String]| {
        let secrets = ["Kind regards", "Cedar", "fieldnotes", "2F7F6B", "budget", "ridge", "Trays", "floorplan", "1920"];
        secrets.iter().filter(|secret| words.iter().any(|word| word.contains(*secret))).count()
    };
    let mut panel = sample_panel(BarStyle::Premium, Catalog::english());
    panel.set_preview(TEXT, BoardPreview::Text { start: "Meeting moved to 15:30, room Cedar".to_owned(), lines: 1 });
    assert_eq!(holds(&words_of(&device, &mut panel)), 9, "all of it shows until then");
    assert!(panel.set_hidden(true, true));
    let hidden = words_of(&device, &mut panel);
    assert_eq!(holds(&hidden), 0, "{hidden:?}");
    assert!(hidden.iter().any(|word| word == Catalog::english().text(BOARD_PRESENTING)));

    // Ctrl+Space shows the one chosen, and the space it types is no search.
    press(&mut panel, StartKey::Select, CONTROL);
    panel.on_board_key(StartKeyEvent::Character(' '));
    assert!(panel.query.is_empty());
    assert_eq!(holds(&words_of(&device, &mut panel)), 1);
    press(&mut panel, StartKey::Down, BARE);
    assert_eq!(holds(&words_of(&device, &mut panel)), 0, "moving on hides it again");
    assert_eq!(enter(&mut panel, BARE), pasted(LINK, false), "a hidden item still pastes");

    panel.set_hidden(true, false);
    let always = words_of(&device, &mut panel);
    assert!(holds(&always) == 0 && !always.iter().any(|word| word == Catalog::english().text(BOARD_PRESENTING)));
}

#[test]
fn the_welcome_lists_nothing_and_an_empty_list_says_why() {
    let device = RenderDevice::new().expect("a render device");
    let mut panel = BoardPanel::new(BoardPhase::Waiting, PanelFilter::All, CLOCK, Catalog::english(), BarStyle::Premium);
    panel.show_welcome();
    let welcome = words_of(&device, &mut panel).join(" ");
    assert!(welcome.contains(Catalog::english().text(BOARD_WELCOME)), "{welcome}");
    panel.set_listed(Arc::new(Listed::default()));
    assert!(words_of(&device, &mut panel).iter().any(|word| word.starts_with("Nothing here yet")));
    let mut searched = sample_panel(BarStyle::Premium, Catalog::english());
    typed(&mut searched, "zebra");
    assert!(words_of(&device, &mut searched).iter().any(|word| word.starts_with("Nothing matches")));
    assert_eq!(enter(&mut searched, BARE), None);
}

#[test]
fn what_a_panel_holds_is_not_in_its_debug_form() {
    let preview = BoardPreview::Text { start: "zebra".to_owned(), lines: 1 };
    let listed = Listed::following(&Listed::default(), vec![Item { names: vec!["zebra".to_owned()], ..item(1, 1, Kind::Text, "zebra", "a.exe") }]);
    assert!(!format!("{preview:?} {listed:?}").contains("zebra"));
}

#[test]
fn hiding_lets_go_of_what_was_read_and_of_what_comes_late() {
    let mut panel = sample_panel(BarStyle::Premium, Catalog::english());
    let read = || BoardPreview::Text { start: "Meeting moved".to_owned(), lines: 1 };
    assert!(panel.set_preview(TEXT, read()) && !panel.take_covered());
    panel.set_hidden(true, true);
    assert!(panel.preview.is_none() && panel.take_covered() && !panel.take_covered(), "once");
    assert!(!panel.set_preview(TEXT, read()) && panel.preview.is_none(), "read before it was hidden");

    press(&mut panel, StartKey::Select, CONTROL);
    assert!(panel.set_preview(TEXT, read()), "the one shown is read again");
    press(&mut panel, StartKey::Down, BARE);
    assert!(panel.preview.is_none() && panel.take_covered());
    press(&mut panel, StartKey::Up, BARE);
    assert!(!panel.take_covered(), "nothing showed");
    panel.set_hidden(false, false);
    assert!(!panel.take_covered());
}

#[test]
fn a_list_that_does_not_come_is_said_to_be_late_until_it_does() {
    let device = RenderDevice::new().expect("a render device");
    let late = Catalog::english().text(BOARD_LATE);
    let mut panel = BoardPanel::new(BoardPhase::Waiting, PanelFilter::All, CLOCK, Catalog::english(), BarStyle::Premium);
    assert!(!panel.tick(CLOCK) && !words_of(&device, &mut panel).join(" ").contains("taking"));
    assert!(panel.tick(CLOCK) && !panel.tick(CLOCK), "drawn again once");
    assert!(late.starts_with(&words_of(&device, &mut panel).into_iter().find(|word| word.starts_with("Your clipboard")).expect("said")));
    panel.set_listed(Arc::new(Listed::default()));
    assert!(!words_of(&device, &mut panel).iter().any(|word| word.starts_with("Your clipboard")));
}
