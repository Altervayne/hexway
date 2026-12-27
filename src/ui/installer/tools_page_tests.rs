//! The modules page as the installer mockup's scene 6 sets it, in
//! English: hidden with no module carried; with one, a fresh install's
//! Install becomes Next and an update offers Change modules; the
//! Hexpick row unticked on a fresh install and ticked as installed on an
//! update, its removal line once unticked, no confirm; Back returns; and
//! the run begins with the boxes as the page leaves them.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::InstallerView;
use super::input::Via;
use super::model::{InstallerFacts, InstallerFlow, InstallerModel, InstallerPage, InstallerProgram, ModuleOffer};
use super::page::{Choices, LineLook, PageSpec, Part, page_spec};
use super::target::{ButtonId, CheckId, InstallerAction, Target};
use super::tools_page::starting_modules;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

fn facts(installed: bool) -> InstallerFacts {
    let hexpick = ModuleOffer { token: "hexpick", name: "Hexpick", size: Some(1_468_006), installed, offered: true, asks_again: false, used_here: false };
    InstallerFacts { version: "1.1.0".to_owned(), modules: vec![hexpick], ..InstallerFacts::default() }
}

fn model(flow: InstallerFlow, facts: InstallerFacts) -> InstallerModel {
    InstallerModel { program: InstallerProgram::Setup, flow, page: InstallerPage::First, facts }
}

fn spec(model: &InstallerModel, choices: Choices) -> PageSpec {
    page_spec(model, choices, Catalog::english())
}

fn button_ids(spec: &PageSpec) -> Vec<ButtonId> {
    spec.buttons.iter().map(|button| button.id).collect()
}

fn enter() -> StartKeyEvent {
    StartKeyEvent::Pressed { key: StartKey::Enter, modifiers: StartModifiers::default(), repeat: false }
}

#[test]
fn with_no_module_carried_the_first_page_installs_and_the_update_offers_no_tools() {
    let none = InstallerFacts { version: "1.1.0".to_owned(), ..InstallerFacts::default() };
    let fresh = spec(&model(InstallerFlow::Install, none.clone()), Choices { tools: true, ..Choices::default() });
    assert_eq!(fresh.heading, "Install Hexway 1.1.0", "the page stays hidden");
    assert_eq!(button_ids(&fresh), [ButtonId::Cancel, ButtonId::Begin]);
    let update = spec(&model(InstallerFlow::Update, none), Choices::default());
    assert!(!button_ids(&update).contains(&ButtonId::ChangeTools));
}

#[test]
fn with_a_module_install_becomes_next_and_an_update_already_asked_offers_change_modules() {
    let fresh = spec(&model(InstallerFlow::Install, facts(false)), Choices::default());
    assert_eq!(button_ids(&fresh), [ButtonId::Cancel, ButtonId::Next]);
    assert_eq!(fresh.buttons[1].label, "Next");
    assert!(fresh.buttons[1].primary);
    let update = spec(&model(InstallerFlow::Update, facts(true)), Choices::default());
    assert_eq!(button_ids(&update), [ButtonId::ChangeTools, ButtonId::Cancel, ButtonId::Begin]);
    assert_eq!(update.buttons[0].label, "Change modules");
}

#[test]
fn the_page_offers_hexpick_unticked_when_fresh_and_says_what_unticking_an_installed_one_removes() {
    let fresh = model(InstallerFlow::Install, facts(false));
    let page = spec(&fresh, Choices { tools: true, modules: starting_modules(fresh.flow, &fresh.facts), ..Choices::default() });
    assert_eq!(page.heading, "Modules");
    assert_eq!(page.leads, [("Extra tools for Hexway. Tick only the ones you want.".to_owned(), true)]);
    let Some(Part::Row { label, help, check, on, size, state, .. }) = page.card.first() else {
        panic!("a row: {:?}", page.card);
    };
    assert_eq!((label.as_str(), *check, *on), ("Hexpick", CheckId::Module(0), false));
    assert_eq!(help, &["A colour picker: copy any colour on the screen."]);
    assert_eq!((size.as_deref(), state), (Some("1.4 MB"), &None));
    assert_eq!(button_ids(&page), [ButtonId::Back, ButtonId::Cancel, ButtonId::Begin]);
    assert_eq!(page.buttons[2].label, "Install");
    let update = model(InstallerFlow::Update, facts(true));
    let ticked = spec(&update, Choices { tools: true, modules: starting_modules(update.flow, &update.facts), ..Choices::default() });
    assert!(matches!(ticked.card.first(), Some(Part::Row { on: true, state: None, .. })), "installed: ticked");
    assert_eq!(ticked.buttons[2].label, "Update");
    let unticked = spec(&update, Choices { tools: true, modules: 0, ..Choices::default() });
    let Some(Part::Row { state, .. }) = unticked.card.first() else {
        panic!("a row");
    };
    assert_eq!(state.as_deref(), Some("Removes Hexpick; its settings and saved files stay."));
}

#[test]
fn next_opens_the_page_back_returns_and_the_run_begins_with_the_module_s_box() {
    let now = Instant::now();
    let fresh = model(InstallerFlow::Install, facts(false));
    let mut view = InstallerView::new(fresh, Catalog::english(), BarStyle::Premium, Duration::from_millis(500));
    assert_eq!(view.on_key(enter(), now).action, InstallerAction::None, "Next goes on to the page");
    assert!(view.choices.tools);
    let via = Via { pointer: false, enter: false, began: now };
    view.activate(Target::Button(ButtonId::Back), via);
    assert!(!view.choices.tools, "Back returns to the first page");
    view.activate(Target::Button(ButtonId::Next), via);
    assert!(view.choices.tools);
    // Ticked as a click on the drawn box ticks it.
    view.choices.modules ^= 1;
    let later = now + Duration::from_secs(1);
    let begun = view.on_key(enter(), later);
    let expected = InstallerAction::Begin { start_with_windows: false, start_menu: true, desktop: false, modules: 1, delete_history: false, look_for_updates: Some(true) };
    assert_eq!(begun.action, expected);
}

#[test]
fn each_module_has_a_row_with_its_own_help_size_and_removal_line() {
    let hexpick = ModuleOffer { token: "hexpick", name: "Hexpick", size: Some(1_468_006), installed: true, offered: true, asks_again: false, used_here: false };
    let hexsnap = ModuleOffer { token: "hexsnap", name: "Hexsnap", size: Some(3_145_728), installed: true, offered: true, asks_again: false, used_here: false };
    let hexspan = ModuleOffer { token: "hexspan", name: "Hexspan", size: Some(943_718), installed: true, offered: true, asks_again: false, used_here: false };
    let all = InstallerFacts { version: "1.1.0".to_owned(), modules: vec![hexpick, hexsnap, hexspan], ..InstallerFacts::default() };
    let update = model(InstallerFlow::Update, all);
    assert_eq!(starting_modules(update.flow, &update.facts), 0b111);
    // Hexsnap unticked, Hexpick and Hexspan kept.
    let page = spec(&update, Choices { tools: true, modules: 0b101, ..Choices::default() });
    let rows: Vec<_> = page
        .card
        .iter()
        .filter_map(|part| match part {
            Part::Row { label, help, check, on, size, state, .. } => {
                Some((label.as_str(), help[0].as_str(), *check, *on, size.clone(), state.clone()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0], ("Hexpick", "A colour picker: copy any colour on the screen.", CheckId::Module(0), true, Some("1.4 MB".to_owned()), None));
    let removes = Some("Removes Hexsnap; its settings and saved files stay.".to_owned());
    let help = "Screenshots, screen recordings and text from the screen.";
    assert_eq!(rows[1], ("Hexsnap", help, CheckId::Module(1), false, Some("3.0 MB".to_owned()), removes));
    let span = "A screen ruler: measure distances and boxes on the screen.";
    assert_eq!(rows[2], ("Hexspan", span, CheckId::Module(2), true, Some("0.9 MB".to_owned()), None));
}

#[test]
fn a_repair_also_offers_the_page_so_setup_run_again_adds_or_removes_a_tool() {
    let repair = model(InstallerFlow::Repair, facts(true));
    let first = spec(&repair, Choices::default());
    assert_eq!(button_ids(&first), [ButtonId::ChangeTools, ButtonId::Close, ButtonId::Begin]);
    let tools = spec(&repair, Choices { tools: true, modules: 0, ..Choices::default() });
    assert_eq!(tools.buttons[2].label, "Repair");
    let quiet = tools.card.last().and_then(|part| match part {
        Part::Line { text, look: LineLook::Quiet, .. } => Some(text.as_str()),
        _ => None,
    });
    assert_eq!(quiet, Some("Run Setup again later to add or remove them."));
}

#[test]
fn an_update_that_never_opens_the_page_keeps_hexpick_installed() {
    let now = Instant::now();
    let update = model(InstallerFlow::Update, facts(true));
    let mut view = InstallerView::new(update, Catalog::english(), BarStyle::Premium, Duration::from_millis(500));
    let InstallerAction::Begin { modules, .. } = view.on_key(enter(), now).action else {
        panic!("the update begins");
    };
    assert_eq!(modules, 1, "the installed module is placed again");
}
