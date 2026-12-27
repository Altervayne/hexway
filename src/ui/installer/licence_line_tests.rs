//! The licence line of the first page, as drawn in every language: whole in
//! the window as it opens, before a fresh install and before an update, its
//! button reached by the pointer and by Tab, and asking for the licence.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::InstallerView;
use super::input::Via;
use super::model::{InstallerFacts, InstallerFlow};
use super::modules_page_tests::{facts, never_offered, view};
use super::target::{InstallerAction, Target};
use crate::locale::Catalog;
use crate::render::RenderDevice;
use crate::render::theme::Palette;
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

/// The first page of `flow` as Setup opens it on a PC with a long name.
pub(super) fn first_page(flow: InstallerFlow, catalog: &'static Catalog) -> InstallerView {
    let folder = r"C:\Users\Someone\AppData\Local\Programs\Hexway".to_owned();
    view(flow, InstallerFacts { folder, folder_default: true, size: 14_680_064, ..facts(never_offered()) }, catalog)
}

#[test]
fn it_shows_whole_as_the_window_opens_and_its_button_asks_for_the_licence() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for flow in [InstallerFlow::Install, InstallerFlow::Update] {
            let mut view = first_page(flow, catalog);
            device.draw_pixels(600, 96, |context| view.draw(context, &Palette::CORRIDOR)).expect("drawn");
            let button = view.box_of(Target::ReadLicence).expect("drawn");
            assert_eq!(view.scroll_limit(), 0.0, "{tag} {flow:?}: nothing to scroll");
            assert!(button.top >= view.body.top && button.bottom <= view.body.bottom, "{tag} {flow:?}: {button:?}");
            let tab = StartKeyEvent::Pressed { key: StartKey::Tab, modifiers: StartModifiers::default(), repeat: false };
            let reached = (0..9).any(|_| {
                view.on_key(tab, Instant::now());
                view.focus == Some(Target::ReadLicence)
            });
            assert!(reached, "{tag} {flow:?}: Tab reaches it");
            let via = Via { pointer: true, enter: false, began: Instant::now() };
            assert_eq!(view.activate(Target::ReadLicence, via).action, InstallerAction::ReadLicence);
        }
    }
}

#[test]
fn a_setup_that_installs_nothing_has_no_licence_line() {
    let elevated = InstallerFacts { elevated: true, ..facts(never_offered()) };
    let page = view(InstallerFlow::Install, elevated, Catalog::english()).spec();
    assert!(!page.card.iter().any(|part| matches!(part, super::page::Part::Licence(_))));
}
