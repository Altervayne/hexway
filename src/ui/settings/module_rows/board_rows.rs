//! Hexboard's page: whether copies are kept, which asks in place with the
//! panel's own welcome before it turns on, its shortcut, what is kept and how
//! long, the pause, the previews, what Windows keeps of its own, the apps left
//! out, and what is stored. The file's own keys change as every module's do;
//! the answer, the pause and the clearing go through the clipboard history.

// -- Crate Imports --
use super::{BoardAction, BoardRow};
use crate::config::{HexboardKey, HidePreviews, HistoryOpens, StoreOperation, exclusion_removal};
use crate::hexboard::AskedLimits;
use crate::locale::Catalog;
use crate::ui::copy::{BOARD_SETUP_UNFINISHED, Phrase};
use crate::ui::hexboard::BoardPause;
use crate::ui::settings::outcome::{SettingsAction, SettingsOutcome};
use crate::ui::settings::row_rule::Reason;
use crate::ui::settings::rows::{Control, ON_OFF, RowId, RowSpec, row};
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsModel, SettingsView, copy};
use crate::ui::size_words;

const fn board(id: BoardRow, words: copy::RowCopy, control: Control) -> RowSpec {
    row(RowId::Board(id), words, None, control)
}

pub(in crate::ui::settings) const HEXBOARD: &[RowSpec] = &[
    board(BoardRow::Keep, copy::BOARD_KEEP, ON_OFF),
    board(BoardRow::Hotkey, copy::BOARD_HOTKEY, Control::Hotkey),
    board(BoardRow::WinV, copy::BOARD_WIN_V, ON_OFF),
    board(BoardRow::Opens, copy::BOARD_OPENS, Control::Segmented(copy::BOARD_OPENS_CHOICES)),
    board(BoardRow::Images, copy::BOARD_KEEP_IMAGES, ON_OFF),
    board(BoardRow::Files, copy::BOARD_KEEP_FILES, ON_OFF),
    board(BoardRow::Formatting, copy::BOARD_KEEP_FORMATTING, ON_OFF),
    board(BoardRow::Items, copy::BOARD_ITEMS, Control::Segmented(copy::BOARD_ITEMS_CHOICES)),
    board(BoardRow::Age, copy::BOARD_AGE, Control::Segmented(copy::BOARD_AGE_CHOICES)),
    board(BoardRow::Pause, copy::BOARD_PAUSE, Control::Segmented(copy::BOARD_PAUSE_CHOICES)),
    board(BoardRow::Previews, copy::BOARD_PREVIEWS, Control::Segmented(copy::BOARD_PREVIEWS_CHOICES)),
    board(BoardRow::WindowsOn, copy::BOARD_WINDOWS_ON, Control::Button(copy::OPEN_WINDOWS_SETTINGS)),
    board(BoardRow::WindowsOff, copy::BOARD_WINDOWS_OFF, Control::Note),
    board(BoardRow::WhileRunning, copy::BOARD_WHILE_RUNNING, Control::Note),
    board(BoardRow::Apps, copy::BOARD_APPS, Control::Lines),
    board(BoardRow::AddApp, copy::BOARD_ADD_APP, Control::Button(copy::BOARD_ADD_APP_BUTTON)),
    board(BoardRow::OpenApps, copy::BOARD_OPEN_APPS, Control::Lines),
    board(BoardRow::Browse, copy::BOARD_BROWSE, Control::Button(copy::BOARD_BROWSE_BUTTON)),
    board(BoardRow::Clear, copy::BOARD_STORED, Control::Confirm(copy::BOARD_CLEAR_BUTTON)),
];

const OPENS: [HistoryOpens; 2] = [HistoryOpens::Hexboard, HistoryOpens::Windows];
const ITEMS: [u32; 5] = [20, 50, 100, 200, 500];
/// The days; 0 keeps an item whatever its age.
const AGES: [u32; 5] = [1, 7, 30, 90, 0];
const PAUSES: [Option<BoardPause>; 4] = [None, Some(BoardPause::HalfHour), Some(BoardPause::Hour), Some(BoardPause::UntilResumed)];
const PREVIEWS: [HidePreviews; 3] = [HidePreviews::Presenting, HidePreviews::Always, HidePreviews::Never];

/// The option chosen in `row`'s segmented control; `None` for a value of the
/// file's that it does not offer.
pub(super) fn chosen(model: &SettingsModel, row: BoardRow) -> Option<usize> {
    let facts = &model.screen_tools.board;
    let settings = &facts.settings;
    match row {
        BoardRow::Opens => OPENS.iter().position(|opens| *opens == settings.clipboard_history),
        BoardRow::Items => ITEMS.iter().position(|items| *items == settings.max_items),
        BoardRow::Age => AGES.iter().position(|days| *days == settings.max_age_days),
        BoardRow::Pause => PAUSES.iter().position(|pause| *pause == facts.paused.as_ref().map(|(pause, _)| *pause)),
        BoardRow::Previews => PREVIEWS.iter().position(|hide| *hide == settings.hide_previews),
        _ => None,
    }
}

/// Whether `row`'s switch is on.
pub(super) fn toggled(model: &SettingsModel, row: BoardRow) -> bool {
    let facts = &model.screen_tools.board;
    match row {
        BoardRow::Keep => facts.keeps,
        BoardRow::Images => facts.settings.keep_images,
        BoardRow::Files => facts.settings.keep_files,
        BoardRow::Formatting => facts.settings.keep_rich,
        _ => false,
    }
}

/// Whether `row` shows: of the two about Windows' own history, the one that
/// says how it is.
pub(super) fn shown(model: &SettingsModel, row: BoardRow) -> bool {
    match row {
        BoardRow::WindowsOn => model.screen_tools.board.windows_history,
        BoardRow::WindowsOff => !model.screen_tools.board.windows_history,
        _ => true,
    }
}

/// The row that reveals `row` while it is hidden in place.
pub(super) fn revealed_by(model: &SettingsModel, row: BoardRow) -> Option<RowId> {
    let hidden = matches!(row, BoardRow::OpenApps | BoardRow::Browse) && !model.screen_tools.board.adding;
    hidden.then_some(RowId::Board(BoardRow::AddApp))
}

/// Why `row` waits.
pub(super) fn reason(model: &SettingsModel, row: BoardRow) -> Option<Reason> {
    let facts = &model.screen_tools.board;
    let text = match (row, facts.stored) {
        (BoardRow::Keep, _) if facts.setup_unfinished => BOARD_SETUP_UNFINISHED,
        (BoardRow::Pause, _) if !facts.keeps => copy::BOARD_PAUSE_WAITS,
        (BoardRow::Clear, None) => copy::BOARD_NOT_READ,
        (BoardRow::Clear, Some((0, _))) => copy::BOARD_NOTHING_STORED,
        _ => return None,
    };
    Some(Reason { text, link: None, holds: true })
}

/// The help of a row whose words follow the history.
pub(super) fn help(model: &SettingsModel, row: BoardRow, catalog: &Catalog) -> Option<String> {
    let facts = &model.screen_tools.board;
    match row {
        BoardRow::Keep if !facts.keeps => Some(catalog.text(copy::BOARD_KEEP_OFF).to_owned()),
        BoardRow::Items | BoardRow::Age => {
            // The size has no row of its own.
            let asks = |about: AskedLimits| if row == BoardRow::Age { about.age } else { about.items || about.total };
            let (items, _) = facts.past_limits.filter(|(_, about)| asks(*about))?;
            Some(Phrase::counted(copy::BOARD_PAST_LIMITS, items).render(catalog))
        }
        BoardRow::Pause => facts.paused.as_ref().map(|(_, words)| words.clone()),
        BoardRow::Clear => {
            let (items, bytes) = facts.stored?;
            let stored = Phrase::counted(copy::BOARD_STORED_NOW, items).with("size", size_words(bytes, catalog));
            Some(stored.render(catalog))
        }
        _ => None,
    }
}

/// The apps with a window open that are not left out yet, each once: its name
/// and its program.
fn open_apps(model: &SettingsModel) -> Vec<(String, String)> {
    let same = |one: &str, other: &str| one.to_lowercase() == other.to_lowercase();
    let left_out = |process: &str| model.screen_tools.board.exclusions.iter().any(|kept| same(&kept.process, process));
    let mut apps: Vec<(String, String)> = Vec::new();
    for window in &model.editor.windows {
        let process = window.process.as_str();
        if !process.is_empty() && !left_out(process) && !apps.iter().any(|(_, known)| same(known, process)) {
            apps.push((window.app_name.clone(), process.to_owned()));
        }
    }
    apps.sort_by_key(|(name, _)| name.to_lowercase());
    apps
}

/// An app's line: its name, its program and its button.
pub(in crate::ui::settings) type AppLine<'a> = (String, String, &'a str);

/// The lines of one of the page's two lists, and what it says while it is
/// empty.
pub(in crate::ui::settings) fn lines<'a>(
    model: &SettingsModel,
    id: RowId,
    catalog: &'a Catalog,
) -> Option<(Vec<AppLine<'a>>, &'a str)> {
    let (lines, button, none) = match id {
        RowId::Board(BoardRow::Apps) => {
            let named = |kept: &crate::config::Exclusion| (kept.name.clone().unwrap_or_else(|| kept.process.clone()), kept.process.clone());
            let kept = model.screen_tools.board.exclusions.iter().map(named).collect();
            (kept, copy::BOARD_APP_REMOVE, copy::BOARD_NO_APP)
        }
        RowId::Board(BoardRow::OpenApps) => (open_apps(model), copy::BOARD_APP_ADD, copy::BOARD_NO_OPEN_APP),
        _ => return None,
    };
    let button = catalog.text(button);
    Some((lines.into_iter().map(|(name, program)| (name, program, button)).collect(), catalog.text(none)))
}

/// How many lines `id` lists.
pub(in crate::ui::settings) fn line_count(model: &SettingsModel, id: RowId) -> usize {
    match id {
        RowId::Board(BoardRow::Apps) => model.screen_tools.board.exclusions.len(),
        RowId::Board(BoardRow::OpenApps) => open_apps(model).len(),
        _ => 0,
    }
}

/// The operation choosing option `index` of `row` makes on Hexboard's file.
pub(super) fn choice_operation(row: BoardRow, index: usize) -> Option<StoreOperation> {
    Some(match row {
        BoardRow::Opens => HexboardKey::ClipboardHistory.operation(OPENS.get(index)?.token()),
        BoardRow::Items => HexboardKey::MaxItems.operation(&ITEMS.get(index)?.to_string()),
        BoardRow::Age => HexboardKey::MaxAgeDays.operation(&AGES.get(index)?.to_string()),
        BoardRow::Previews => HexboardKey::HidePreviews.operation(PREVIEWS.get(index)?.token()),
        _ => return None,
    })
}

/// The file key `row`'s switch writes; none for the answer to whether copies
/// are kept.
pub(super) fn switch_key(row: BoardRow) -> Option<HexboardKey> {
    Some(match row {
        BoardRow::Images => HexboardKey::KeepImages,
        BoardRow::Files => HexboardKey::KeepFiles,
        BoardRow::Formatting => HexboardKey::KeepRich,
        _ => return None,
    })
}

impl SettingsView {
    /// What activating a control of Hexboard's page does, where that is no
    /// plain change to its file.
    pub(super) fn board_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        let facts = &self.model.screen_tools.board;
        let act = |action| Some(SettingsOutcome::action(SettingsAction::Board(action)));
        match target {
            Target::Toggle(RowId::Board(BoardRow::Keep)) if facts.keeps => act(BoardAction::Keep(false)),
            Target::Toggle(row @ RowId::Board(BoardRow::Keep)) => Some(self.open_confirm(row)),
            Target::Segment(RowId::Board(row @ BoardRow::Pause), index) => match PAUSES.get(index) {
                // The same length again starts it over.
                Some(None) if chosen(&self.model, row) == Some(index) => Some(SettingsOutcome::redraw(true)),
                Some(pause) => act(BoardAction::Pause(*pause)),
                None => Some(SettingsOutcome::unchanged()),
            },
            Target::Button(RowId::Board(BoardRow::WindowsOn)) => {
                Some(SettingsOutcome::action(SettingsAction::OpenWindowsPage("ms-settings:clipboard")))
            }
            Target::Button(RowId::Board(BoardRow::AddApp)) => {
                self.model.screen_tools.board.adding = !facts.adding;
                Some(SettingsOutcome::redraw(true))
            }
            Target::Button(RowId::Board(BoardRow::Browse)) => act(BoardAction::BrowseProgram),
            Target::Line(RowId::Board(BoardRow::Apps), index) => {
                let Some(kept) = facts.exclusions.get(index) else {
                    return Some(SettingsOutcome::unchanged());
                };
                let app = kept.name.clone().unwrap_or_else(|| kept.process.clone());
                Some(SettingsOutcome::action(SettingsAction::ScreenTool {
                    label: Phrase::new(copy::BOARD_APP_REMOVED).with("app", app),
                    operation: exclusion_removal(kept),
                    coalesce: None,
                }))
            }
            Target::Line(RowId::Board(BoardRow::OpenApps), index) => match open_apps(&self.model).into_iter().nth(index) {
                Some((app, program)) => act(BoardAction::LeaveOut { program, app }),
                None => Some(SettingsOutcome::unchanged()),
            },
            _ => None,
        }
    }
}
