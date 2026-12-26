//! What the uninstaller says of what goes and what stays: the end of a run
//! that left something behind, and the sheet that names every folder sent to
//! the Recycle Bin.

// -- Crate Imports --
use super::copy;
use super::model::{InstallerFlow, InstallerPage, InstallerProgram, LeftBehind, SettingsEnd, TaskbarEnd};
use super::page::{Choices, LineLook, Part};
use super::page_tests::{facts, lines, setup, spec};
use super::target::ButtonId;
use crate::config::product_folder_names;
use crate::locale::Catalog;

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

#[test]
fn the_sheet_names_every_folder_an_uninstall_sends_in_every_language() {
    for catalog in crate::locale::offered_languages().filter_map(Catalog::bundled) {
        let folders = catalog.text(copy::SHEET_FOLDERS);
        for product in product_folder_names() {
            assert!(folders.contains(product), "{}: {product} goes, and the sheet does not say so: {folders}", catalog.tag());
        }
    }
}
