//! The line that asks whether Hexway looks for updates: on the first page of a
//! fresh install, once on that of an update that never asked, and nowhere
//! else; what it says ticked and unticked; and what comes with it, Installed
//! apps named on the last page and the page that offers a kept version.

// -- Crate Imports --
use super::model::{FinishCase, InstallerFacts, InstallerFlow, InstallerModel, InstallerPage, InstallerProgram};
use super::page::{Choices, PageSpec, Part, page_spec};
use super::page_tests::facts;
use super::target::{ButtonId, CheckId, InstallerAction};
use super::unasked::{begin_unasked, begin_with, starting_choices};
use crate::locale::Catalog;

fn shown(flow: InstallerFlow, page: InstallerPage, facts: InstallerFacts, choices: Choices) -> PageSpec {
    let model = InstallerModel { program: InstallerProgram::Setup, flow, page, facts };
    page_spec(&model, choices, Catalog::english())
}

/// The line's box and its words, when the first page of `flow` has it.
fn look(flow: InstallerFlow, facts: InstallerFacts, choices: Choices) -> Option<(bool, String)> {
    shown(flow, InstallerPage::First, facts, choices).card.into_iter().find_map(|part| match part {
        Part::Check { check: CheckId::LookForUpdates, on, aside, .. } => Some((on, aside.unwrap_or_default())),
        _ => None,
    })
}

#[test]
fn the_line_is_ticked_on_a_fresh_install_and_says_what_it_asks_of_github() {
    let choices = starting_choices(InstallerFlow::Install, &facts());
    let ticked = look(InstallerFlow::Install, facts(), choices).expect("asked");
    assert_eq!(ticked, (true, "Hexway asks GitHub about once a day.".to_owned()));
    let unticked = Choices { look_for_updates: false, ..choices };
    let unticked = look(InstallerFlow::Install, facts(), unticked).expect("asked");
    assert_eq!(unticked, (false, "You can turn this on later in Settings > About.".to_owned()));
}

#[test]
fn an_update_asks_once_and_never_when_hexway_started_it() {
    let asks = |flow, facts: InstallerFacts| look(flow, facts, Choices::default()).is_some();
    assert!(asks(InstallerFlow::Update, facts()), "no Setup asked yet");
    for answer in [true, false] {
        assert!(!asks(InstallerFlow::Update, InstallerFacts { updates_answer: Some(answer), ..facts() }), "{answer}");
    }
    let updating = InstallerFacts { updating: true, ..facts() };
    assert!(!asks(InstallerFlow::Update, updating.clone()));
    let begun = begin_unasked(InstallerFlow::Update, &updating);
    assert!(matches!(begun, Some(InstallerAction::Begin { look_for_updates: None, .. })), "no answer: {begun:?}");
    assert!(!asks(InstallerFlow::Repair, facts()) && !asks(InstallerFlow::Older, facts()));
    assert!(!asks(InstallerFlow::Install, InstallerFacts { elevated: true, ..facts() }), "it installs nothing");
}

#[test]
fn what_the_person_answered_goes_with_the_run() {
    let begun = |on| begin_with(InstallerFlow::Install, &facts(), Choices { look_for_updates: on, ..Choices::default() });
    for on in [true, false] {
        assert!(matches!(begun(on), InstallerAction::Begin { look_for_updates: Some(kept), .. } if kept == on));
    }
}

#[test]
fn installed_apps_is_named_on_the_last_page_of_a_fresh_install_alone() {
    let named = |flow, page| {
        let page = shown(flow, page, facts(), Choices::default());
        page.card.iter().any(|part| matches!(part, Part::Line { text, .. } if text.starts_with("Hexway also appears in Installed apps")))
    };
    let finish = || InstallerPage::Finish(FinishCase::default());
    assert!(named(InstallerFlow::Install, finish()));
    assert!(!named(InstallerFlow::Install, InstallerPage::First), "nothing is installed yet");
    assert!(!named(InstallerFlow::Update, finish()) && !named(InstallerFlow::Repair, finish()));
}

#[test]
fn a_kept_version_is_offered_with_the_way_on_and_closing_changes_nothing() {
    let page = shown(InstallerFlow::Repair, InstallerPage::WayBack, InstallerFacts { way_back: Some("0.9.0".to_owned()), ..facts() }, Choices::default());
    assert_eq!(page.heading, "Go back to Hexway 0.9.0?");
    let ids: Vec<ButtonId> = page.buttons.iter().map(|button| button.id).collect();
    assert_eq!(ids, [ButtonId::Close, ButtonId::GoOn, ButtonId::PutBack]);
    assert!(page.buttons[0].escape && page.buttons[2].primary);
    assert_eq!(page.buttons[2].label, "Put 0.9.0 back");
}
