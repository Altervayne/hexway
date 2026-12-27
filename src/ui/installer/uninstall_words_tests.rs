//! What the uninstaller says of what goes and what stays: the end of a run
//! that left something behind, and the sheet that names every folder sent to
//! the Recycle Bin.

// -- Crate Imports --
use super::copy;
use super::model::{
    InstallerFlow, InstallerPage, InstallerProgram, LeftBehind, ProgressStep, RunFailure, RunProgress, SettingsEnd, TaskbarEnd,
};
use super::page::{Choices, LineLook, Part};
use super::page_tests::{facts, lines, setup, spec};
use super::target::ButtonId;
use super::uninstall_page::sheet_paragraphs;
use crate::config::product_folder_names;
use crate::locale::Catalog;

#[test]
fn the_end_names_quietly_what_else_stays() {
    let mut model = setup(InstallerFlow::Uninstall, InstallerPage::First, facts());
    model.program = InstallerProgram::Uninstaller;
    let folder = r"C:\Users\Me\AppData\Local\Programs\Hexway".to_owned();
    let left = LeftBehind { folder: Some(folder.clone()), other_sign_in: true, recording: false };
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

#[test]
fn a_recording_still_on_in_the_settings_is_said_at_the_end_and_where_the_uninstall_stopped() {
    let words = "Hexboard's recording could not be turned off in your settings. Nothing is recorded while Hexway is not running.";
    let mut model = setup(InstallerFlow::Uninstall, InstallerPage::First, facts());
    model.program = InstallerProgram::Uninstaller;
    let left = LeftBehind { recording: true, ..LeftBehind::default() };
    model.page = InstallerPage::Done { settings: SettingsEnd::Kept, taskbar: TaskbarEnd::Unchanged, left };
    assert!(lines(&spec(&model, Choices::default())).contains(&(words.to_owned(), LineLook::Reason)));
    for (failure, said) in [(RunFailure::OtherStillRecording, true), (RunFailure::Other, false)] {
        let failure = Some(failure);
        model.page = InstallerPage::Progress(RunProgress { steps: vec![ProgressStep::Remove], index: 0, fraction: 0.5, lock_from: 0, failure });
        let stopped = spec(&model, Choices::default());
        assert!(matches!(&stopped.failure[0], Part::Line { text, .. } if text.contains("run the uninstaller again")));
        let also = stopped.failure.iter().any(|part| matches!(part, Part::Line { text, .. } if text == words));
        assert_eq!(also, said, "{failure:?}");
    }
}

#[test]
fn the_copies_hexway_made_for_its_shelf_are_named_only_where_there_are_any() {
    let mut model = setup(InstallerFlow::Uninstall, InstallerPage::First, facts());
    model.program = InstallerProgram::Uninstaller;
    for catalog in crate::locale::offered_languages().filter_map(Catalog::bundled) {
        let words = catalog.text(copy::REMOVE_COPIES);
        for there in [false, true] {
            model.facts.copies_there = there;
            let page = super::uninstall_page::uninstall_page(&model.facts, Choices { remove_settings: true, ..Choices::default() }, catalog);
            let help = page.card.iter().any(|part| matches!(part, Part::Row { help, .. } if help.iter().any(|line| line == words)));
            let sheet = sheet_paragraphs(there, catalog).1[0].contains(words);
            assert_eq!((help, sheet), (there, there), "{}", catalog.tag());
        }
    }
}

#[test]
fn the_sheet_names_every_folder_an_uninstall_sends_in_every_language() {
    for catalog in crate::locale::offered_languages().filter_map(Catalog::bundled) {
        let folders = catalog.text(copy::SHEET_FOLDERS);
        for product in product_folder_names() {
            assert!(folders.contains(product), "{}: {product} goes, and the sheet does not say so: {folders}", catalog.tag());
        }
    }
}
