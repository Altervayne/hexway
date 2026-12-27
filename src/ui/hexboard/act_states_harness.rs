//! The panel with something open over it or said under its head, for the
//! tests that draw or measure it.

// -- Std Imports --
use std::sync::Arc;
use std::time::Duration;

// -- Crate Imports --
use super::board_harness::{CLOCK, COLOUR, FILE, FILES, IMAGE, LINK, MISSING, TEXT, sample_items, sample_panel};
use super::confirms::AskWhat;
use super::item_menu::MenuOf;
use super::win_v_line::WelcomeStop;
use super::{BoardNotes, BoardPanel, BoardPaused, WinVOffer};
use crate::config::BarStyle;
use crate::hexboard::{Item, Listed};
use crate::locale::Catalog;
use crate::render::LogicalPoint;
use crate::ui::copy::BOARD_CLEARED;

/// Every state: its name and the panel in it.
pub(in crate::ui) fn act_states(style: BarStyle, catalog: &'static Catalog) -> Vec<(&'static str, BoardPanel)> {
    let panel = || sample_panel(style, catalog);
    let menu = |of: MenuOf| {
        let mut panel = panel();
        match of {
            MenuOf::Item(id) => {
                panel.select(Some(id));
                panel.open_menu(of, LogicalPoint { x: 90.0, y: 140.0 }, true);
            }
            _ => {
                panel.toggle_head_menu(of);
            }
        }
        panel
    };
    let ask = |what: AskWhat, armed: bool, ticked: bool| {
        let mut panel = panel();
        panel.ask(what, None);
        if let Some(ask) = panel.acts.ask.as_mut() {
            // Half way through a delay no slow picture outlives.
            let slow = ask.arming.at_least(Duration::from_secs(120)).aged(Duration::from_secs(60));
            ask.arming = if armed { ask.arming.aged(Duration::from_secs(5)) } else { slow };
            ask.ticked = ticked;
        }
        panel
    };
    let noted = |notes: BoardNotes| {
        let mut panel = panel();
        panel.set_notes(notes);
        panel
    };
    let none = BoardNotes::default;
    let never = |program: &str, app: &str| AskWhat::NeverKeep { program: program.to_owned(), app: app.to_owned() };
    let deleted = |said: bool| {
        let mut panel = panel();
        panel.delete_item(Some(TEXT));
        panel.set_undo(Some(0.7));
        if said {
            panel.say_gone();
        }
        panel
    };
    let mut full = panel();
    full.refuse_pin();
    let mut off = menu(MenuOf::More);
    off.set_notes(BoardNotes { off: true, ..none() });
    let mut hidden = panel();
    hidden.set_hidden(true, false);
    hidden.set_notes(BoardNotes { paused: Some(BoardPaused::UntilResumed), ..none() });
    let mut replaced = panel();
    replaced.set_double_click(Duration::from_secs(120));
    replaced.show_welcome();
    replaced.offer_win_v(Some(WinVOffer::default()));
    if let Some(arming) = replaced.acts.welcome.as_mut() {
        *arming = arming.aged(Duration::from_secs(60));
    }
    replaced.say(catalog.text(BOARD_CLEARED).to_owned(), 4);
    let mut empty_off = noted(BoardNotes { off: true, ..none() });
    empty_off.set_listed(Arc::default());
    let mut refusing = panel();
    refusing.show_welcome();
    refusing.offer_win_v(Some(WinVOffer { chosen: Some(false), waits: None }));
    (refusing.acts.welcome, refusing.acts.welcome_at) = (None, WelcomeStop::NotNow);
    let mut tool = panel();
    let named = |item: Item| if item.id == FILE { Item { names: vec!["setup.exe".to_owned()], ..item } } else { item };
    tool.set_listed(Arc::new(Listed::following(&Listed::default(), sample_items().into_iter().map(named).collect())));
    tool.select(Some(FILE));
    tool.open_menu(MenuOf::Item(FILE), LogicalPoint { x: 90.0, y: 140.0 }, true);
    vec![
        ("menu", menu(MenuOf::Item(TEXT))),
        ("menu-link", menu(MenuOf::Item(LINK))),
        ("menu-colour", menu(MenuOf::Item(COLOUR))),
        ("menu-image", menu(MenuOf::Item(IMAGE))),
        ("menu-file", menu(MenuOf::Item(FILE))),
        ("menu-tool", tool),
        ("menu-files", menu(MenuOf::Item(FILES))),
        ("menu-gone", menu(MenuOf::Item(MISSING))),
        ("menu-pause", menu(MenuOf::Pause)),
        ("menu-more", off),
        ("ask-clear", ask(AskWhat::Clear, true, false)),
        ("ask-clear-pins", ask(AskWhat::Clear, true, true)),
        ("welcome-arming", replaced),
        ("ask-arming", ask(AskWhat::Clear, false, false)),
        ("ask-everything", ask(AskWhat::Everything, true, false)),
        ("ask-never", ask(never("Paintworks.exe", "Paintworks"), true, true)),
        ("ask-never-one", ask(never("chat.exe", "Chat"), true, false)),
        ("undo", deleted(false)),
        ("undo-said", deleted(true)),
        ("pin-full", full),
        ("line-paused", noted(BoardNotes { paused: Some(BoardPaused::Until(CLOCK.now + 1_800_000)), ..none() })),
        ("line-paused-hidden", hidden),
        ("line-withheld", noted(BoardNotes { withheld: true, ..none() })),
        ("line-large", noted(BoardNotes { too_large: Some(48 << 20), ..none() })),
        ("line-in-use", noted(BoardNotes { in_use: true, ..none() })),
        ("line-list-left", noted(BoardNotes { list_left: true, ..none() })),
        ("line-setup-unfinished", noted(BoardNotes { off: true, setup_unfinished: true, ..none() })),
        ("line-off", noted(BoardNotes { off: true, ..none() })),
        ("line-off-empty", empty_off),
        ("welcome-not-now", refusing),
        ("line-unsaved", noted(BoardNotes { unsaved: true, ..none() })),
        ("line-key-lost", noted(BoardNotes { key_lost: true, ..none() })),
        ("line-rebuilt", noted(BoardNotes { rebuilt: true, ..none() })),
        ("line-held", noted(BoardNotes { held: 34, ..none() })),
    ]
}
