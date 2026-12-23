//! Every page's words and parts as the mockup sets them, in English: what a
//! first page says over what is installed and what runs, a progress page's
//! Cancel and its failures' ways out, the end of a run and of an uninstall,
//! and the confirms, whose button that acts never carries "Enter:".

// -- Crate Imports --
use super::confirm::{ConfirmId, confirm_words};
use super::model::{
    Busy, FinishCase, FinishProblem, InstallerFacts, InstallerFlow, InstallerModel, InstallerPage, InstallerProgram,
    LeftBehind, NotOpened, ProgressStep, RunFailure, RunProgress, SettingsEnd, TaskbarEnd,
};
use super::page::{Choices, FooterStart, LineLook, PageSpec, Part, page_spec};
use super::target::{ButtonId, CheckId};
use crate::locale::Catalog;

fn facts() -> InstallerFacts {
    InstallerFacts {
        version: "1.1.0".to_owned(),
        installed: Some("1.0.0".to_owned()),
        folder: r"C:\Users\Me\AppData\Local\Programs\Hexway".to_owned(),
        size: 9_169_920,
        drive: r"C:\".to_owned(),
        free: Some(4_300_000),
        ..InstallerFacts::default()
    }
}

fn setup(flow: InstallerFlow, page: InstallerPage, facts: InstallerFacts) -> InstallerModel {
    InstallerModel { program: InstallerProgram::Setup, flow, page, facts }
}

fn spec(model: &InstallerModel, choices: Choices) -> PageSpec {
    page_spec(model, choices, Catalog::english())
}

fn lines(spec: &PageSpec) -> Vec<(String, LineLook)> {
    spec.card
        .iter()
        .chain(&spec.failure)
        .filter_map(|part| match part {
            Part::Line { text, look, .. } => Some((text.clone(), *look)),
            Part::Where { text, .. } => Some((text.clone(), LineLook::Plain)),
            Part::Row { .. } | Part::Check { .. } => None,
        })
        .collect()
}

fn buttons(spec: &PageSpec) -> Vec<(ButtonId, bool, bool, bool)> {
    spec.buttons.iter().map(|button| (button.id, button.primary, button.escape, button.disabled)).collect()
}

#[test]
fn a_fresh_install_shows_where_it_goes_and_start_with_windows_follows_another_copy_s_value() {
    let mut facts = facts();
    facts.installed = None;
    facts.run_other = true;
    let model = setup(InstallerFlow::Install, InstallerPage::First, facts);
    let page = spec(&model, Choices { start_menu: true, start_with_windows: true, ..Choices::default() });
    assert_eq!(page.heading, "Install Hexway 1.1.0");
    assert_eq!(page.leads.len(), 2);
    assert!(lines(&page)[0].0.starts_with(r"Installs in C:\Users\Me\AppData\Local\Programs\Hexway (8.7 MB)"));
    let Some(Part::Check { check, on, below, .. }) = page.card.get(page.card.len() - 2) else {
        panic!("Start with Windows comes before the quiet line: {:?}", page.card);
    };
    assert_eq!((*check, *on), (CheckId::StartWithWindows, true));
    assert_eq!(below, &["Start with Windows will open the installed Hexway."], "the value is pointed at this install");
    assert_eq!(page.start, FooterStart::Language);
    assert_eq!(buttons(&page), [(ButtonId::Cancel, false, true, false), (ButtonId::Begin, true, false, false)]);
}

#[test]
fn a_setup_run_elevated_or_short_of_room_installs_nothing() {
    let mut short = facts();
    short.installed = None;
    short.space_short = true;
    let page = spec(&setup(InstallerFlow::Install, InstallerPage::First, short), Choices::default());
    let Part::Where { notes, .. } = &page.card[0] else {
        panic!("the refusal sits under the where line");
    };
    assert_eq!(notes[0].text, r"Hexway needs 8.7 MB on C:\, and only 4.1 MB is free.");
    assert!(notes[0].try_again);
    assert!(buttons(&page)[1].3, "Install waits");
    let mut elevated = facts();
    elevated.elevated = true;
    let page = spec(&setup(InstallerFlow::Update, InstallerPage::First, elevated), Choices::default());
    assert_eq!(lines(&page)[0], ("Setup is running as administrator. Close it and open it normally.".to_owned(), LineLook::Critical));
    assert_eq!(buttons(&page), [(ButtonId::Close, false, true, false), (ButtonId::Begin, true, false, true)]);
}

#[test]
fn an_update_over_a_busy_hexway_holding_the_taskbar_says_so_in_order() {
    let mut facts = facts();
    facts.running = true;
    facts.holding = true;
    facts.busy = Some(Busy::Bluetooth);
    facts.unfinished = true;
    let page = spec(&setup(InstallerFlow::Update, InstallerPage::First, facts), Choices::default());
    assert_eq!(page.heading, "Update Hexway to 1.1.0");
    let words: Vec<String> = lines(&page).into_iter().map(|(text, _)| text).collect();
    assert_eq!(
        words,
        [
            "The last install did not finish. Setup finishes it now.",
            "Installed now: 1.0.0.",
            r"Installs in C:\Users\Me\AppData\Local\Programs\Hexway (8.7 MB).",
            "Your settings stay as they are.",
            "Hexway closes for a moment and opens again.",
            "The Windows taskbar shows for a moment, then Hexway takes its place again.",
            "Bluetooth turns back on first.",
        ]
    );
    assert_eq!(lines(&page)[6].1, LineLook::Reason);
}

#[test]
fn an_update_over_a_hexway_with_unsaved_edits_says_they_are_lost_in_both_languages() {
    let mut facts = facts();
    facts.running = true;
    facts.busy = Some(Busy::UnsavedEdit);
    let page = spec(&setup(InstallerFlow::Update, InstallerPage::First, facts), Choices::default());
    let last = lines(&page).last().cloned().expect("a busy line");
    assert_eq!(last, ("Unsaved changes in the Hexsnap editor are lost.".to_owned(), LineLook::Reason));
    let french = Catalog::bundled("fr").expect("bundled");
    let said = french.text(super::copy::BUSY_UNSAVED_EDIT);
    assert_eq!(said, "Les modifications non enregistr\u{e9}es de l'\u{e9}diteur Hexsnap sont perdues.");
}

#[test]
fn repair_offers_close_and_an_older_setup_makes_close_the_primary() {
    let repair = spec(&setup(InstallerFlow::Repair, InstallerPage::First, facts()), Choices::default());
    assert_eq!(buttons(&repair), [(ButtonId::Close, false, true, false), (ButtonId::Begin, true, false, false)]);
    let mut older = facts();
    older.version = "1.0.0".to_owned();
    older.installed = Some("1.1.0".to_owned());
    let page = spec(&setup(InstallerFlow::Older, InstallerPage::First, older), Choices::default());
    assert_eq!(page.heading, "A newer Hexway is installed");
    assert_eq!(page.buttons[0].label, "Install 1.0.0 anyway");
    assert_eq!(buttons(&page), [(ButtonId::Anyway, false, false, false), (ButtonId::Close, true, true, false)]);
}

fn progress(failure: Option<RunFailure>, index: usize) -> InstallerPage {
    let steps = vec![ProgressStep::Check, ProgressStep::Copy, ProgressStep::Close, ProgressStep::ShortcutsUpdate, ProgressStep::Reopen];
    InstallerPage::Progress(RunProgress { steps, index, fraction: 0.5, lock_from: 3, failure })
}

#[test]
fn cancel_stops_working_at_the_commit_point_and_never_works_in_an_uninstall() {
    let mut facts = facts();
    facts.holding = true;
    let open = spec(&setup(InstallerFlow::Update, progress(None, 1), facts.clone()), Choices::default());
    assert_eq!(buttons(&open), [(ButtonId::Cancel, false, true, false)]);
    let progress_spec = open.progress.expect("a bar");
    assert_eq!(progress_spec.step.as_deref(), Some("Copying Hexway"));
    assert!(progress_spec.note.is_some(), "the taskbar shows for a moment");
    let locked = spec(&setup(InstallerFlow::Update, progress(None, 3), facts.clone()), Choices::default());
    assert_eq!(buttons(&locked), [(ButtonId::Cancel, false, true, true)]);
    assert_eq!(locked.start, FooterStart::Reason("Can no longer be stopped: a few seconds left.".to_owned()));
    let mut uninstall = setup(InstallerFlow::Uninstall, progress(None, 0), facts);
    uninstall.program = InstallerProgram::Uninstaller;
    assert!(buttons(&spec(&uninstall, Choices::default()))[0].3, "no Cancel once started");
}

#[test]
fn each_failure_says_what_still_stands_and_offers_its_way_out() {
    let model = |failure| setup(InstallerFlow::Update, progress(Some(failure), 2), facts());
    let stuck = spec(&model(RunFailure::NotQuitting), Choices::default());
    assert_eq!(lines(&stuck)[1].0, "Nothing changed: Hexway 1.0.0 is still running.");
    assert_eq!(stuck.buttons.iter().map(|button| button.id).collect::<Vec<_>>(), [ButtonId::Cancel, ButtonId::End, ButtonId::TryAgain]);
    assert!(stuck.progress.expect("a bar").step.is_some(), "still on Closing Hexway");
    let held = spec(&model(RunFailure::InUse), Choices::default());
    assert_eq!(lines(&held)[1].0, "Hexway was not updated; 1.0.0 still works.");
    assert!(held.progress.expect("a bar").step.is_none(), "the step it stopped on would be stale");
    let pinned = spec(&model(RunFailure::SavePoint), Choices::default());
    assert_eq!(lines(&pinned)[1].0, "Nothing changed: Hexway 1.0.0 was reopened.");
    let full = spec(&setup(InstallerFlow::Install, progress(Some(RunFailure::DiskFull), 1), facts()), Choices::default());
    assert_eq!(lines(&full)[1].0, "Nothing was installed.");
    assert_eq!(buttons(&full), [(ButtonId::Close, true, true, false)]);
}

#[test]
fn an_uninstall_the_taskbar_holds_up_says_why_and_offers_only_to_try_again() {
    let busy = "Another Hexway task is putting the Windows taskbar back.";
    let again = "Nothing was removed. Try again in a moment.";
    for (failure, first, second) in [
        (RunFailure::TaskbarBusy { goes_on_next: false }, busy, again),
        (RunFailure::TaskbarBusy { goes_on_next: true }, busy, "Nothing was removed yet. The next try removes Hexway anyway."),
        (RunFailure::TaskbarUnchecked { goes_on_next: false }, "Windows has not put its taskbar's auto-hide setting back yet.", again),
        (
            RunFailure::TaskbarUnchecked { goes_on_next: true },
            "Windows is still not answering about its taskbar.",
            "Nothing was removed yet. The next try removes Hexway anyway, and you may need to check auto-hide in the Windows taskbar settings.",
        ),
    ] {
        let mut stopped = setup(InstallerFlow::Uninstall, progress(Some(failure), 0), facts());
        stopped.program = InstallerProgram::Uninstaller;
        let page = spec(&stopped, Choices::default());
        let said = lines(&page);
        assert_eq!((said[0].0.as_str(), said[1].0.as_str()), (first, second));
        assert_eq!(page.buttons.iter().map(|button| button.id).collect::<Vec<_>>(), [ButtonId::Cancel, ButtonId::TryAgain]);
    }
}

#[test]
fn another_build_of_the_same_version_names_the_build_and_ends_plainly() {
    let facts = InstallerFacts { installed: Some("1.1.0".to_owned()), other_build: true, ..facts() };
    let page = spec(&setup(InstallerFlow::Update, InstallerPage::First, facts.clone()), Choices::default());
    assert_eq!(page.heading, "Update Hexway 1.1.0 to this build");
    assert_eq!(lines(&page)[0].0, "Installed now: 1.1.0, a different build.");
    assert!(!lines(&page).iter().any(|(text, _)| text.contains("SHA") || text.contains("fingerprint")));
    for case in [FinishCase::default(), FinishCase { problem: Some(FinishProblem::Breakaway), ..FinishCase::default() }] {
        let finish = spec(&setup(InstallerFlow::Update, InstallerPage::Finish(case), facts.clone()), Choices::default());
        assert_eq!(finish.heading, "Hexway 1.1.0 is updated");
    }
}

#[test]
fn the_finish_page_says_whether_hexway_runs_again_or_opens_now() {
    let fresh = spec(&setup(InstallerFlow::Install, InstallerPage::Finish(FinishCase::default()), facts()), Choices::default());
    assert_eq!(fresh.heading, "Hexway is installed");
    assert!(matches!(fresh.card.last(), Some(Part::Row { check: CheckId::OpenNow, .. })));
    assert_eq!(fresh.start, FooterStart::Language);
    let ended = FinishCase { reopened: true, ended: true, ..FinishCase::default() };
    let updated = spec(&setup(InstallerFlow::Update, InstallerPage::Finish(ended), facts()), Choices::default());
    assert_eq!(updated.heading, "Hexway is updated to 1.1.0");
    assert_eq!(lines(&updated).len(), 2, "running again, and the taskbar stays");
    let gone = FinishCase { problem: Some(FinishProblem::NotOpened(NotOpened::Removed)), ..FinishCase::default() };
    let removed = spec(&setup(InstallerFlow::Install, InstallerPage::Finish(gone), facts()), Choices::default());
    assert_eq!(buttons(&removed), [(ButtonId::Close, true, true, false)], "no download page to offer");
    let breakaway = FinishCase { problem: Some(FinishProblem::Breakaway), ..FinishCase::default() };
    let update = spec(&setup(InstallerFlow::Update, InstallerPage::Finish(breakaway), facts()), Choices::default());
    assert!(lines(&update)[0].0.starts_with("Hexway is updated but could not reopen"));
}

#[test]
fn the_uninstaller_keeps_settings_unless_asked_and_ends_honestly() {
    let mut facts = facts();
    facts.sign_in_this = true;
    let mut model = setup(InstallerFlow::Uninstall, InstallerPage::First, facts);
    model.program = InstallerProgram::Uninstaller;
    let keep = spec(&model, Choices::default());
    let words: Vec<String> = lines(&keep).into_iter().map(|(text, _)| text).collect();
    assert_eq!(words[0], "Removes Hexway and Start with Windows.", "no shortcut names this install");
    assert!(words.contains(&"Your settings stay on this PC, so a later install finds them.".to_owned()));
    let remove = spec(&model, Choices { remove_settings: true, sheet: true, ..Choices::default() });
    assert!(!lines(&remove).iter().any(|(text, _)| text.starts_with("Your settings stay")));
    assert!(matches!(remove.card.last(), Some(Part::Row { info: true, sheet: true, .. })));
    let refused = SettingsEnd::NotRecycled(vec![r"C:\Users\Me\AppData\Roaming\Hexway".to_owned()]);
    model.page = InstallerPage::Done { settings: refused, taskbar: TaskbarEnd::Unchanged, left: LeftBehind::default() };
    let done = spec(&model, Choices::default());
    assert_eq!(lines(&done).len(), 1, "a taskbar never hidden is not named");
    assert_eq!(done.buttons.iter().map(|button| button.id).collect::<Vec<_>>(), [ButtonId::OpenFolder, ButtonId::Close]);
    model.page = InstallerPage::Done { settings: SettingsEnd::Recycled, taskbar: TaskbarEnd::Back, left: LeftBehind::default() };
    assert_eq!(lines(&spec(&model, Choices::default()))[0].0, "The Windows taskbar is back.");
}

#[test]
fn a_confirm_s_button_that_acts_names_its_verb_alone_and_the_safe_one_keeps_esc() {
    let mut model = setup(InstallerFlow::Update, progress(None, 1), facts());
    let cancel = confirm_words(ConfirmId::Cancel, &model, Catalog::english());
    assert_eq!(cancel.question, "Stop updating? Hexway 1.0.0 stays as it was.");
    assert_eq!((cancel.yes.as_str(), cancel.no.as_str()), ("Stop", "Esc: Keep updating"));
    let plain = confirm_words(ConfirmId::End, &model, Catalog::english());
    assert!(!plain.question.contains("Bluetooth"));
    // A routine is the one line the page says; the guard still warns.
    model.facts.busy = Some(Busy::Routine);
    model.facts.bluetooth_guard = true;
    let end = confirm_words(ConfirmId::End, &model, Catalog::english());
    assert!(end.question.contains("Bluetooth may stay off"));
    let remove = confirm_words(ConfirmId::Remove, &model, Catalog::english());
    assert_eq!(remove.no, "Esc: Keep my settings");
    for id in [ConfirmId::Cancel, ConfirmId::End, ConfirmId::Older, ConfirmId::Remove] {
        for catalog in crate::locale::offered_languages().filter_map(Catalog::bundled) {
            let words = confirm_words(id, &model, catalog);
            assert!(!words.yes.contains(':'), "{} {id:?}: {}", catalog.tag(), words.yes);
        }
    }
}

#[test]
fn the_end_names_quietly_what_else_stays() {
    let mut model = setup(InstallerFlow::Uninstall, InstallerPage::First, facts());
    model.program = InstallerProgram::Uninstaller;
    let folder = r"C:\Users\Me\AppData\Local\Programs\Hexway".to_owned();
    let left = LeftBehind { folder: Some(folder.clone()), other_sign_in: true };
    model.page = InstallerPage::Done { settings: SettingsEnd::Kept, taskbar: TaskbarEnd::Unchanged, left: left.clone() };
    let done = spec(&model, Choices::default());
    let words = lines(&done);
    assert_eq!(words.len(), 3);
    assert!(words.iter().all(|(_, look)| *look == LineLook::Plain), "nothing went wrong");
    assert!(matches!(&done.card[1], Part::Line { paths, .. } if *paths == [folder.clone()]));
    assert_eq!(words[2].0, "Start with Windows opens another program, so it was left as it is.");
    assert_eq!(done.buttons.iter().map(|button| button.id).collect::<Vec<_>>(), [ButtonId::OpenFolder, ButtonId::Close]);
    let refused = SettingsEnd::NotRecycled(vec![folder.clone()]);
    model.page = InstallerPage::Done { settings: refused, taskbar: TaskbarEnd::Unchanged, left };
    let both = spec(&model, Choices::default());
    let opens = both.buttons.iter().filter(|button| button.id == ButtonId::OpenFolder).count();
    assert_eq!(opens, 1, "one Open folder for both");
}
