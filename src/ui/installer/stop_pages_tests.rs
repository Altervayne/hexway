//! The pages of a Setup that waits for work not saved, meets a busy Hexway or
//! one in another session, or put a version that does not start back, and of
//! an update with nothing to do: each names its reason, what stands, and
//! only the ways out it has.

// -- Crate Imports --
use super::model::{
    Busy, InstallerFacts, InstallerFlow, InstallerModel, InstallerPage, InstallerProgram, NoUpdate, ProgressStep,
    RunFailure, RunProgress,
};
use super::page::{Choices, PageSpec, Part, page_spec};
use super::page_tests::facts;
use super::target::ButtonId;
use crate::locale::Catalog;

fn shown(page: InstallerPage, facts: InstallerFacts) -> PageSpec {
    let model = InstallerModel { program: InstallerProgram::Setup, flow: InstallerFlow::Update, page, facts };
    page_spec(&model, Choices::default(), Catalog::english())
}

fn stopped(failure: RunFailure, facts: InstallerFacts) -> PageSpec {
    let steps = vec![ProgressStep::Check, ProgressStep::Copy, ProgressStep::Close, ProgressStep::Placing, ProgressStep::Reopen];
    shown(InstallerPage::Progress(RunProgress { steps, index: 2, fraction: 0.0, lock_from: 3, failure: Some(failure) }), facts)
}

fn words(parts: &[Part]) -> Vec<&str> {
    let mut words = Vec::new();
    for part in parts {
        let Part::Line { text, .. } = part else { panic!("only lines: {part:?}") };
        words.push(text.as_str());
    }
    words
}

fn ids(page: &PageSpec) -> Vec<ButtonId> {
    page.buttons.iter().map(|button| button.id).collect()
}

#[test]
fn work_not_saved_is_named_with_what_to_do_and_never_offers_to_end_hexway() {
    let cases = [
        (Busy::Recording, "Hexsnap is recording.", "Nothing changed yet. Stop the recording, then try again."),
        (Busy::Exporting, "Hexsnap is still exporting your video.", "Nothing changed yet. Let it finish, then try again."),
        (
            Busy::UnsavedEdit,
            "Your changes in the Hexsnap editor are not saved.",
            "Nothing changed yet. Save or close the editor, then try again.",
        ),
    ];
    for (busy, first, second) in cases {
        let page = stopped(RunFailure::Unsaved(busy), facts());
        assert_eq!(words(&page.failure), [first, second]);
        assert_eq!(ids(&page), [ButtonId::Cancel, ButtonId::TryAgain]);
    }
}

#[test]
fn an_update_hexway_asked_for_never_offers_to_end_it() {
    let asked = InstallerFacts { updating: true, ..facts() };
    assert_eq!(ids(&stopped(RunFailure::NotQuitting, asked)), [ButtonId::Cancel, ButtonId::TryAgain]);
}

#[test]
fn a_version_that_does_not_start_offers_the_one_before_and_esc_changes_nothing() {
    let page = stopped(RunFailure::DoesNotStart, facts());
    assert_eq!(words(&page.failure), ["Hexway 1.1.0 does not start.", "You can go back to Hexway 1.0.0."]);
    assert_eq!(ids(&page), [ButtonId::Close, ButtonId::TryAgain, ButtonId::PutBack]);
    assert_eq!(page.buttons[2].label, "Put 1.0.0 back");
    assert!(page.buttons[0].escape && page.buttons[2].primary);
    let back = stopped(RunFailure::WentBack { opened: true }, facts());
    assert_eq!(words(&back.failure), ["Hexway 1.1.0 does not start, so Hexway 1.0.0 is back.", "It is running again."]);
    assert_eq!(ids(&back), [ButtonId::Close]);
    assert_eq!(ids(&stopped(RunFailure::NotPutBack, facts())), [ButtonId::Close, ButtonId::TryAgain]);
    // 0.9.0 is kept since an earlier update: 1.0.0 never started either.
    let earlier = stopped(RunFailure::DoesNotStart, InstallerFacts { way_back: Some("0.9.0".to_owned()), ..facts() });
    assert_eq!(earlier.buttons[2].label, "Put 0.9.0 back");
}

#[test]
fn a_busy_hexway_ends_the_update_and_another_session_is_waited_for() {
    let busy = stopped(RunFailure::Busy(Busy::Routine), facts());
    assert_eq!(words(&busy.failure), ["A routine is running in Hexway.", "Nothing changed. Update again when this is done."]);
    assert_eq!(ids(&busy), [ButtonId::Close]);
    let elsewhere = stopped(RunFailure::OtherSession, facts());
    assert_eq!(words(&elsewhere.failure)[0], "Hexway still runs in another Windows session of yours.");
    assert_eq!(ids(&elsewhere), [ButtonId::Cancel, ButtonId::TryAgain]);
}

#[test]
fn an_update_with_nothing_to_do_says_why_and_only_closes() {
    let cases = [
        (NoUpdate::Same, "Hexway 1.1.0 is already installed."),
        (NoUpdate::Newer, "The installed Hexway 1.0.0 is newer than 1.1.0."),
        (NoUpdate::NotInstalled, "Hexway is not installed on this PC."),
    ];
    for (reason, why) in cases {
        let page = shown(InstallerPage::NoUpdate(reason), facts());
        assert_eq!(words(&page.card), [why, "Nothing changed."]);
        assert_eq!(ids(&page), [ButtonId::Close]);
    }
}

#[test]
fn a_program_that_hangs_with_work_is_said_plainly_with_what_ending_it_costs() {
    let page = stopped(RunFailure::NotAnswering(Busy::UnsavedEdit), facts());
    assert_eq!(words(&page.failure)[0], "Hexway is not responding, and it holds work that is not saved.");
    assert!(words(&page.failure)[1].contains("Task Manager, that work is lost."));
    assert_eq!(ids(&page), [ButtonId::Cancel, ButtonId::TryAgain], "Setup never ends it");
    assert_eq!(ids(&stopped(RunFailure::MaybeRunning, facts())), [ButtonId::Cancel, ButtonId::TryAgain]);
}
