//! About's update rows: there only while something looks for updates, what
//! each answer says and offers, and the switch as one step of the history.

// -- Crate Imports --
use super::{UpdatesFacts, buttons, check_failed, help};
use crate::config::{BarStyle, Edit};
use crate::locale::{Catalog, offered_languages};
use crate::render::theme::Palette;
use crate::render::{LogicalSize, RenderDevice};
use crate::ui::glass_frame_tests::Frame;
use crate::ui::settings::pages::Page;
use crate::ui::settings::row_rule::row_shown;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::values::{toggle_edit, toggle_state};
use crate::ui::settings::{SettingsAction, SettingsModel, SettingsPainter, SettingsView, test_model};
use crate::ui::update::sample_tests::{AT, version};
use crate::ui::update::{AboutUpdates, CheckFailure, UpdateAct};

impl SettingsView {
    /// Scroll so the update rows stand in the window.
    pub(in crate::ui) fn show_update_rows(&mut self) {
        self.scroll = self.scroll_limit();
        let top = self.layout.row(RowId::Version).map(|row| row.bounds.top);
        if let Some(top) = top {
            self.scroll = (top - 40.0).clamp(0.0, self.scroll_limit()).round();
        }
    }
}

fn model(about: AboutUpdates) -> SettingsModel {
    SettingsModel { updates: Some(UpdatesFacts { about, today: AT.day }), ..test_model::model() }
}

fn every_answer() -> Vec<AboutUpdates> {
    let new = version("1.4.1");
    let mut all = vec![
        AboutUpdates::NeverChecked,
        AboutUpdates::Asking,
        AboutUpdates::UpToDate { at: AT },
        AboutUpdates::Found { version: new, at: Some(AT), under_way: false },
        AboutUpdates::Found { version: new, at: None, under_way: true },
        AboutUpdates::FoundElsewhere { version: new },
        AboutUpdates::Skipped { version: new },
        AboutUpdates::Updated { from: version("1.4.0"), at: AT },
    ];
    use CheckFailure::{NoConnection, NotHexway, NothingYet, ProxyPassword, Stale};
    let whys = [NoConnection, ProxyPassword, NothingYet, NotHexway, Stale];
    all.extend(whys.map(|why| AboutUpdates::Failed { at: AT, why }));
    all
}

#[test]
fn both_rows_are_absent_until_something_looks_for_updates() {
    for row in [RowId::Updates, RowId::LookForUpdates] {
        assert!(!row_shown(&test_model::model(), Page::About, 0, row));
        assert!(row_shown(&model(AboutUpdates::NeverChecked), Page::About, 0, row));
    }
}

#[test]
fn each_answer_offers_what_can_be_done_about_it() {
    use UpdateAct::{Check, Details, DownloadPage, Update, WhatIsNew};
    let new = version("1.4.1");
    let acts = |about| buttons(about).into_iter().map(|button| (button.act, !button.disabled)).collect::<Vec<_>>();
    assert_eq!(acts(AboutUpdates::UpToDate { at: AT }), [(Check, true)]);
    assert_eq!(acts(AboutUpdates::Asking), [(Check, false)], "one question at a time");
    let found = |under_way| AboutUpdates::Found { version: new, at: Some(AT), under_way };
    assert_eq!(acts(found(false)), [(Details, true), (Update, true)]);
    assert_eq!(acts(found(true)), [(Details, true), (Update, false)]);
    assert_eq!(acts(AboutUpdates::FoundElsewhere { version: new }), [(Details, true), (DownloadPage, true)]);
    assert_eq!(acts(AboutUpdates::Skipped { version: new }), [(Details, true), (Check, true)]);
    assert_eq!(acts(AboutUpdates::Updated { from: new, at: AT }), [(WhatIsNew, true), (Check, true)]);
    assert_eq!(acts(AboutUpdates::Failed { at: AT, why: CheckFailure::Stale }), [(Check, true)]);
}

#[test]
fn an_answer_says_when_and_only_a_failed_check_is_marked() {
    let words = |model: &SettingsModel| help(model, RowId::Updates, Catalog::english()).expect("words");
    let mut up_to_date = model(AboutUpdates::UpToDate { at: AT });
    up_to_date.settings.updates.check = true;
    let holds = words(&up_to_date);
    up_to_date.settings.updates.check = false;
    assert_ne!(words(&up_to_date), holds, "with the checks off, only when the last one was");
    for about in every_answer() {
        let model = model(about);
        assert!(!words(&model).is_empty());
        assert_eq!(check_failed(&model, RowId::Updates), matches!(about, AboutUpdates::Failed { why, .. } if why != CheckFailure::NothingYet));
        assert_eq!(help(&model, RowId::Version, Catalog::english()), None);
    }
}

#[test]
fn a_page_with_no_version_yet_is_said_plainly_and_never_as_a_lost_connection() {
    let model = model(AboutUpdates::Failed { at: AT, why: CheckFailure::NothingYet });
    let words = |tag| help(&model, RowId::Updates, Catalog::bundled(tag).expect("bundled")).expect("words");
    assert_eq!(words("en"), "There is nothing to download yet.");
    assert_ne!(words("fr"), words("en"));
}

#[test]
fn the_switch_is_one_step_that_can_be_taken_back() {
    let mut model = model(AboutUpdates::NeverChecked);
    assert!(!toggle_state(&model, RowId::LookForUpdates), "off until the person says so");
    model.settings.updates.check = true;
    assert!(toggle_state(&model, RowId::LookForUpdates));
    let (edit, step) = toggle_edit(&model, RowId::LookForUpdates).expect("an edit");
    assert_eq!(edit, Edit::LookForUpdates(false));
    assert_eq!(step.render(Catalog::english()), "Automatic update check off");
    model.settings.updates.check = false;
    assert_eq!(toggle_edit(&model, RowId::LookForUpdates).map(|(edit, _)| edit), Some(Edit::LookForUpdates(true)));
}

#[test]
fn the_buttons_stand_in_the_card_in_every_language_and_a_click_asks_for_their_act() {
    let device = RenderDevice::new().expect("a render device");
    let size = LogicalSize { width: 720.0, height: 700.0 };
    for tag in offered_languages() {
        for about in every_answer() {
            let mut view = SettingsView::new(model(about), BarStyle::Premium, Catalog::bundled(tag).expect("bundled"));
            view.go_to(Page::About);
            view.set_size(size);
            for _ in 0..2 {
                Frame::of(&device, &mut SettingsPainter { view: &mut view, palette: &Palette::CORRIDOR }, size, 96);
                view.show_update_rows();
            }
            Frame::of(&device, &mut SettingsPainter { view: &mut view, palette: &Palette::CORRIDOR }, size, 96);
            let shown: Vec<UpdateAct> =
                view.hits.iter().filter_map(|(_, target)| if let Target::Update(act) = target { Some(*act) } else { None }).collect();
            let wanted: Vec<UpdateAct> = buttons(about).into_iter().filter(|button| !button.disabled).map(|button| button.act).collect();
            assert_eq!(shown, wanted, "{tag}: {about:?}");
            let mut last = 0.0;
            for (bounds, _) in view.hits.iter().filter(|(_, target)| matches!(target, Target::Update(_))) {
                assert!(bounds.left >= last && bounds.right <= size.width, "{tag}: {about:?}");
                last = bounds.right;
            }
            for act in wanted {
                let outcome = view.activate(Target::Update(act), std::time::Instant::now());
                assert_eq!(outcome.action, SettingsAction::Update(act));
            }
        }
    }
}
