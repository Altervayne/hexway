//! The uninstaller's pages: the first, which keeps the settings by default
//! and makes removing them a choice that asks first, with a sheet saying
//! what goes; and the end, which says the Windows taskbar is back only when
//! it had been hidden, where settings the Recycle Bin refused stay, and when
//! auto-hide could not be put back or Hexboard's recording turned off, and quietly what else stays: the install
//! folder holding files of the person's own, a Start with Windows naming
//! another program.

// -- Crate Imports --
use super::copy;
use super::model::{InstallerFacts, LeftBehind, SettingsEnd, TaskbarEnd};
use super::page::{Choices, FooterButton, FooterStart, LineLook, PageSpec, Part, busy_line, line};
use super::target::{ButtonId, CheckId};
use crate::locale::Catalog;
use crate::ui::controls::ButtonKind;

/// The uninstaller's first page.
pub(in crate::ui) fn uninstall_page(facts: &InstallerFacts, choices: Choices, catalog: &Catalog) -> PageSpec {
    let text = |key| catalog.text(key).to_owned();
    // The shortcuts are named when one still names this install, Start with
    // Windows when its value does.
    let removes = match (facts.shortcuts_there, facts.sign_in_this) {
        (true, true) => copy::REMOVES,
        (true, false) => copy::REMOVES_SHORT,
        (false, true) => copy::REMOVES_SIGN_IN,
        (false, false) => copy::REMOVES_PROGRAM,
    };
    let mut card = vec![line(text(removes), LineLook::Plain)];
    if facts.holding {
        card.push(line(text(copy::TASKBAR_COMES_BACK), LineLook::Plain));
    }
    if facts.running {
        card.push(line(text(copy::UNINSTALL_RUNNING), LineLook::Plain));
    }
    if !choices.remove_settings {
        card.push(line(text(copy::KEEPS), LineLook::Plain));
    }
    let help = if facts.history_there { copy::REMOVE_SETTINGS_HELP_HISTORY } else { copy::REMOVE_SETTINGS_HELP };
    card.push(Part::Row {
        logo: None,
        label: text(copy::REMOVE_SETTINGS),
        help: if choices.remove_settings { std::iter::once(help).chain(facts.copies_there.then_some(copy::REMOVE_COPIES)).map(text).collect() } else { Vec::new() },
        check: CheckId::RemoveSettings,
        on: choices.remove_settings,
        disabled: false,
        info: choices.remove_settings,
        sheet: choices.remove_settings && choices.sheet,
        size: None,
        state: None,
    });
    card.extend(busy_line(facts.busy, catalog));
    PageSpec {
        heading: text(copy::UNINSTALL_TITLE),
        leads: Vec::new(),
        card,
        progress: None,
        failure: Vec::new(),
        start: FooterStart::None,
        buttons: vec![
            FooterButton {
                id: ButtonId::Cancel,
                label: text(copy::CANCEL),
                kind: ButtonKind::Plain,
                disabled: false,
                primary: false,
                escape: true,
            },
            FooterButton {
                id: ButtonId::Uninstall,
                label: text(copy::UNINSTALL),
                kind: ButtonKind::Accent,
                disabled: false,
                primary: true,
                escape: false,
            },
        ],
    }
}

/// The sheet's paragraphs: the first with its bold lead, then the others.
/// Hexway's copies of files are named when there are any (`copies`).
pub(in crate::ui) fn sheet_paragraphs(copies: bool, catalog: &Catalog) -> (String, [String; 4]) {
    let text = |key| catalog.text(key).to_owned();
    let goes = if copies { format!("{} {}", text(copy::SHEET_GOES), text(copy::REMOVE_COPIES)) } else { text(copy::SHEET_GOES) };
    (
        text(copy::SHEET_GOES_LEAD),
        [goes, text(copy::SHEET_FOLDERS), text(copy::SHEET_EXPORTS), text(copy::SHEET_NEVER)],
    )
}

/// The uninstall's end.
pub(in crate::ui) fn done_page(
    settings: &SettingsEnd,
    taskbar: TaskbarEnd,
    left: &LeftBehind,
    catalog: &Catalog,
) -> PageSpec {
    let text = |key| catalog.text(key).to_owned();
    let plain = |id, key| FooterButton {
        id,
        label: text(key),
        kind: ButtonKind::Plain,
        disabled: false,
        primary: false,
        escape: false,
    };
    let mut card = Vec::new();
    let mut buttons = Vec::new();
    // The taskbar is named only when it had been hidden: a person who never
    // replaced it is not told about something that never changed.
    match taskbar {
        TaskbarEnd::Unchanged => {}
        TaskbarEnd::Back => card.push(line(text(copy::TASKBAR_IS_BACK), LineLook::Plain)),
        TaskbarEnd::AutoHideNotBack => {
            card.push(line(text(copy::DONE_AUTO_HIDE), LineLook::Reason));
            buttons.push(plain(ButtonId::OpenTaskbarSettings, copy::OPEN_TASKBAR_SETTINGS));
        }
    }
    match settings {
        SettingsEnd::Kept => card.push(line(text(copy::DONE_KEPT), LineLook::Plain)),
        SettingsEnd::Recycled => card.push(line(text(copy::DONE_RECYCLED), LineLook::Plain)),
        SettingsEnd::NotRecycled(folders) => {
            card.push(Part::Line {
                text: text(copy::DONE_NOT_RECYCLED),
                look: LineLook::Reason,
                refusal: None,
                paths: folders.clone(),
            });
            buttons.push(plain(ButtonId::OpenFolder, copy::OPEN_FOLDER));
        }
    }
    if left.recording {
        card.push(line(text(copy::STILL_RECORDING), LineLook::Reason));
    }
    // What stays apart from the settings, said quietly: nothing went wrong.
    if let Some(folder) = &left.folder {
        card.push(Part::Line {
            text: text(copy::DONE_FOLDER_STAYS),
            look: LineLook::Plain,
            refusal: None,
            paths: vec![folder.clone()],
        });
        if !buttons.iter().any(|button| button.id == ButtonId::OpenFolder) {
            buttons.push(plain(ButtonId::OpenFolder, copy::OPEN_FOLDER));
        }
    }
    if left.other_sign_in {
        card.push(line(text(copy::DONE_OTHER_SIGN_IN), LineLook::Plain));
    }
    buttons.push(FooterButton {
        kind: ButtonKind::Accent,
        primary: true,
        escape: true,
        ..plain(ButtonId::Close, copy::CLOSE)
    });
    PageSpec {
        heading: text(copy::DONE),
        leads: Vec::new(),
        card,
        progress: None,
        failure: Vec::new(),
        start: FooterStart::None,
        buttons,
    }
}
