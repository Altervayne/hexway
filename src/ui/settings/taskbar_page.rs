//! The Windows taskbar page, reached from About: one switch that replaces
//! the Windows taskbar, and the flow it unfolds in place. Turning it on
//! changes nothing yet: the page says what changes, what must be on the main
//! bar first, and offers Replace now or Not now. Replace now hides the
//! taskbar at once on a 15 s trial, kept from the page or the chip on the
//! main bar; turning the switch off brings it back at once and never asks.
//! The way back and Windows' own taskbar settings are always there. The
//! application decides everything; the page shows its facts and hands back
//! what was asked.

// Submodules.
#[cfg(test)]
mod taskbar_harness;

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::model::SettingsModel;
use super::outcome::{SettingsAction, SettingsOutcome};
use super::pages::Page;
use super::rows::{Control, ON_OFF, RowId, RowSpec, row};
use super::target::Target;
use crate::locale::Catalog;

/// Where the takeover stands, as the page shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TaskbarState {
    /// Hexway runs beside the Windows taskbar.
    #[default]
    Beside,
    /// The switch was turned on: what changes shows, and Replace now waits.
    Flow,
    /// The taskbar hid and comes back in `seconds` unless kept; `updated`
    /// when a Windows feature update asks again.
    Trial { seconds: u32, updated: bool },
    Kept,
}

/// What the page knows of the takeover.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskbarFacts {
    pub state: TaskbarState,
    /// `config.ini`'s line that locks the takeover off.
    pub locked: Option<String>,
    /// Hexway cannot keep its note about the taskbar on this PC.
    pub unavailable: bool,
    /// The last hold ended without Hexway giving the taskbar back.
    pub unclean: bool,
    /// Start, the tray, quick settings and the clock are on the main bar.
    pub checklist_met: bool,
    /// The Windows key switches: what the flow offers, or what holds now.
    pub win_key: WinKeySwitch,
    pub shortcuts: WinKeySwitch,
}

/// A Windows key switch as the page shows it: on, off, or locked off with the
/// `config.ini` line that locks it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum WinKeySwitch {
    #[default]
    Off,
    On,
    Locked(String),
}

impl WinKeySwitch {
    /// Whether the switch shows on.
    pub fn is_on(&self) -> bool {
        matches!(self, WinKeySwitch::On)
    }
}

/// What the page asks of the application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskbarAction {
    /// The switch turned on: unfold the flow; or folded again by Not now.
    OpenFlow,
    CloseFlow,
    ReplaceNow,
    Keep,
    /// The switch turned off, or Bring it back during the trial.
    BringBack,
    /// Put what the checklist asks for on the main bar.
    AddStatusModules,
    /// A Windows key switch took a new value: the flow's choice, or the
    /// Keyboard page's at once.
    ChooseWinKey(WinKeySwitch),
    ChooseShortcuts(WinKeySwitch),
}

pub(in crate::ui) const TASKBAR: &[RowSpec] = &[
    row(RowId::TaskbarBack, copy::TASKBAR_BACK, None, Control::Button(copy::COLOURS_BACK_BUTTON)),
    row(RowId::ReplaceTaskbar, copy::REPLACE_TASKBAR, None, ON_OFF),
    row(RowId::TaskbarChanges, copy::TASKBAR_CHANGES, None, Control::Note),
    row(RowId::WinKeyShortcutsFlow, copy::WIN_KEY_SHORTCUTS, None, ON_OFF),
    row(RowId::WinKeyStartFlow, copy::WIN_KEY_START, None, ON_OFF),
    row(RowId::TaskbarChecklist, copy::TASKBAR_CHECKLIST, None, Control::Button(copy::ADD_THEM)),
    row(RowId::StartWithWindows, copy::START_WITH_WINDOWS, None, ON_OFF),
    row(RowId::ReplaceNow, copy::REPLACE_NOW, None, Control::Button(copy::REPLACE_NOW_BUTTON)),
    row(RowId::NotNow, copy::NOT_NOW, None, Control::Button(copy::NOT_NOW_BUTTON)),
    row(RowId::KeepTaskbar, copy::KEEP_TASKBAR, None, Control::Button(copy::KEEP_BUTTON)),
    row(RowId::BringTaskbarBack, copy::BRING_TASKBAR_BACK, None, Control::Button(copy::BRING_BACK_BUTTON)),
    row(RowId::TaskbarWayBack, copy::TASKBAR_WAY_BACK, None, Control::Note),
    row(RowId::TaskbarWindows, copy::TASKBAR_WINDOWS, None, Control::Button(copy::WINDOWS_TASKBAR_BUTTON)),
];

/// About's way to the page.
pub(in crate::ui) const TASKBAR_PAGE: RowSpec =
    row(RowId::TaskbarPage, copy::TASKBAR_PAGE, None, Control::Button(copy::TASKBAR_PAGE_BUTTON));

/// Whether the page's row `id` shows; `None` for a row of another page.
pub(in crate::ui) fn taskbar_row_shown(model: &SettingsModel, id: RowId) -> Option<bool> {
    let state = model.taskbar.state;
    Some(match id {
        RowId::TaskbarChanges
        | RowId::TaskbarChecklist
        | RowId::ReplaceNow
        | RowId::NotNow
        | RowId::WinKeyStartFlow
        | RowId::WinKeyShortcutsFlow => state == TaskbarState::Flow,
        RowId::KeepTaskbar => matches!(state, TaskbarState::Trial { .. }),
        RowId::BringTaskbarBack => matches!(state, TaskbarState::Trial { .. }),
        _ => return None,
    })
}

/// Whether search may offer the row `id`: the flow's and the trial's rows
/// answer only once the switch unfolded them, so search leads to the switch.
pub(in crate::ui) fn searchable(id: RowId) -> bool {
    !matches!(
        id,
        RowId::TaskbarChanges
            | RowId::TaskbarChecklist
            | RowId::ReplaceNow
            | RowId::NotNow
            | RowId::KeepTaskbar
            | RowId::BringTaskbarBack
            | RowId::WinKeyStartFlow
            | RowId::WinKeyShortcutsFlow
    )
}

/// Whether Hexway holds the Windows taskbar's place now.
pub(in crate::ui) fn replaces(model: &SettingsModel) -> bool {
    matches!(model.taskbar.state, TaskbarState::Trial { .. } | TaskbarState::Kept)
}

/// Whether the switch shows on.
pub(in crate::ui) fn replace_on(model: &SettingsModel) -> bool {
    model.taskbar.state != TaskbarState::Beside
}

/// Whether the page's row `id` answers nothing now.
pub(in crate::ui) fn taskbar_held(model: &SettingsModel, id: RowId) -> bool {
    let facts = &model.taskbar;
    match id {
        RowId::ReplaceTaskbar => facts.state == TaskbarState::Beside && (facts.locked.is_some() || facts.unavailable),
        RowId::ReplaceNow => !facts.checklist_met || facts.locked.is_some() || facts.unavailable,
        RowId::TaskbarChecklist => facts.checklist_met,
        RowId::WinKeyStartFlow | RowId::WinKeyStart => matches!(facts.win_key, WinKeySwitch::Locked(_)),
        RowId::WinKeyShortcutsFlow | RowId::WinKeyShortcuts => matches!(facts.shortcuts, WinKeySwitch::Locked(_)),
        _ => false,
    }
}

/// The help the page's row `id` says now, over its own; `None` to keep it.
pub(in crate::ui) fn taskbar_help(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<String> {
    let facts = &model.taskbar;
    let then = |first: String, next: &str| catalog.fill(copy::THEN, [first.as_str(), next]);
    match id {
        RowId::ReplaceTaskbar => Some(match facts.state {
            TaskbarState::Kept => catalog.text(copy::REPLACE_KEPT).to_owned(),
            TaskbarState::Trial { seconds, updated: false } => catalog.fill(copy::REPLACE_TRIAL, [&seconds.to_string()]),
            TaskbarState::Trial { seconds, updated: true } => {
                catalog.fill(copy::REPLACE_UPDATE_TRIAL, [&seconds.to_string()])
            }
            TaskbarState::Flow => catalog.text(copy::REPLACE_FLOW).to_owned(),
            TaskbarState::Beside => match (&facts.locked, facts.unavailable, facts.unclean) {
                (Some(line), _, _) => catalog.fill(copy::REPLACE_LOCKED, [line]),
                (None, true, _) => catalog.text(copy::REPLACE_UNAVAILABLE).to_owned(),
                (None, false, true) => catalog.text(copy::TASKBAR_CRASHED).to_owned(),
                (None, false, false) => return None,
            },
        }),
        RowId::TaskbarChanges => {
            let sentences = [copy::CHANGE_ENDED, copy::CHANGE_AUTO_HIDE, copy::CHANGE_TRAY, copy::CHANGE_START, copy::CHANGE_MISSING];
            Some(sentences.into_iter().fold(catalog.text(copy::CHANGE_HIDDEN).to_owned(), |words, next| {
                then(words, catalog.text(next))
            }))
        }
        RowId::TaskbarChecklist if !facts.checklist_met => Some(catalog.text(copy::CHECKLIST_MISSING).to_owned()),
        // The keyboard switches: a locked one names its line, wherever it
        // shows; the flow's choices say what they mean in the flow.
        RowId::WinKeyStartFlow | RowId::WinKeyStart => match (&facts.win_key, id) {
            (WinKeySwitch::Locked(line), _) => Some(catalog.fill(copy::WIN_KEY_LOCKED, [line])),
            (_, RowId::WinKeyStartFlow) => Some(catalog.text(copy::WIN_KEY_FLOW_HELP).to_owned()),
            _ => None,
        },
        RowId::WinKeyShortcutsFlow | RowId::WinKeyShortcuts => match (&facts.shortcuts, id) {
            (WinKeySwitch::Locked(line), _) => Some(catalog.fill(copy::WIN_KEY_LOCKED, [line])),
            (_, RowId::WinKeyShortcutsFlow) => Some(catalog.text(copy::WIN_KEY_FLOW_HELP).to_owned()),
            _ => None,
        },
        // Rows elsewhere that say Hexway changes nothing in Windows say what
        // it does while it holds the taskbar's place.
        RowId::Welcome | RowId::WindowsTaskbar if replaces(model) => Some(catalog.text(copy::REPLACE_KEPT).to_owned()),
        RowId::WayBack if replaces(model) => Some(catalog.text(copy::TASKBAR_WAY_BACK_HELP).to_owned()),
        _ => None,
    }
}

impl SettingsView {
    /// Activate a target of the Windows taskbar page; `None` for any other.
    pub(in crate::ui) fn taskbar_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        let facts = &self.model.taskbar;
        let action = match target {
            Target::Button(RowId::TaskbarPage) => return Some(self.open_page(Page::Taskbar)),
            Target::Button(RowId::TaskbarBack) => return Some(self.open_page(Page::About)),
            Target::Toggle(RowId::ReplaceTaskbar) => match facts.state {
                TaskbarState::Beside if taskbar_held(&self.model, RowId::ReplaceTaskbar) => return Some(SettingsOutcome::unchanged()),
                TaskbarState::Beside => TaskbarAction::OpenFlow,
                TaskbarState::Flow => TaskbarAction::CloseFlow,
                TaskbarState::Trial { .. } | TaskbarState::Kept => TaskbarAction::BringBack,
            },
            Target::Toggle(RowId::WinKeyStartFlow) | Target::Toggle(RowId::WinKeyStart) => {
                let next = !facts.win_key.is_on();
                TaskbarAction::ChooseWinKey(if next { WinKeySwitch::On } else { WinKeySwitch::Off })
            }
            Target::Toggle(RowId::WinKeyShortcutsFlow) | Target::Toggle(RowId::WinKeyShortcuts) => {
                let next = !facts.shortcuts.is_on();
                TaskbarAction::ChooseShortcuts(if next { WinKeySwitch::On } else { WinKeySwitch::Off })
            }
            Target::Button(RowId::TaskbarChecklist) if !facts.checklist_met => TaskbarAction::AddStatusModules,
            Target::Button(RowId::ReplaceNow) if !taskbar_held(&self.model, RowId::ReplaceNow) => TaskbarAction::ReplaceNow,
            Target::Button(RowId::NotNow) => TaskbarAction::CloseFlow,
            Target::Button(RowId::KeepTaskbar) => TaskbarAction::Keep,
            Target::Button(RowId::BringTaskbarBack) => TaskbarAction::BringBack,
            Target::Button(RowId::TaskbarWindows) => {
                return Some(SettingsOutcome::action(SettingsAction::OpenWindowsPage("ms-settings:taskbar")));
            }
            Target::Button(RowId::TaskbarChecklist | RowId::ReplaceNow) => return Some(SettingsOutcome::unchanged()),
            _ => return None,
        };
        Some(SettingsOutcome::action(SettingsAction::Taskbar(action)))
    }

    fn open_page(&mut self, page: Page) -> SettingsOutcome {
        self.go_to(page);
        SettingsOutcome::redraw(true)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    // -- Crate Imports --
    use super::super::model::SettingsModel;
    use super::super::rows::RowId;
    use super::{TaskbarFacts, TaskbarState, replace_on, taskbar_help, taskbar_held, taskbar_row_shown};
    use super::super::inline_confirm::question_of;
    use super::super::pages::Page;
    use super::super::rows::{Control, page_rows};
    use super::super::search::search_rows;
    use super::super::test_model::model;
    use crate::locale::Catalog;

    fn with(facts: TaskbarFacts) -> SettingsModel {
        SettingsModel { taskbar: facts, ..model() }
    }

    const FLOW_ROWS: [RowId; 4] = [RowId::TaskbarChanges, RowId::TaskbarChecklist, RowId::ReplaceNow, RowId::NotNow];

    #[test]
    fn the_flow_shows_only_after_the_switch_and_the_trial_only_during_it() {
        let beside = with(TaskbarFacts::default());
        assert!(!replace_on(&beside));
        for row in FLOW_ROWS.into_iter().chain([RowId::KeepTaskbar, RowId::BringTaskbarBack]) {
            assert_eq!(taskbar_row_shown(&beside, row), Some(false), "{row:?}");
        }
        let flow = with(TaskbarFacts { state: TaskbarState::Flow, checklist_met: true, ..TaskbarFacts::default() });
        assert!(replace_on(&flow));
        for row in FLOW_ROWS {
            assert_eq!(taskbar_row_shown(&flow, row), Some(true), "{row:?}");
        }
        assert_eq!(taskbar_row_shown(&flow, RowId::KeepTaskbar), Some(false));
        let trial = with(TaskbarFacts { state: TaskbarState::Trial { seconds: 9, updated: false }, ..TaskbarFacts::default() });
        assert_eq!(taskbar_row_shown(&trial, RowId::KeepTaskbar), Some(true));
        assert_eq!(taskbar_row_shown(&trial, RowId::BringTaskbarBack), Some(true));
        assert_eq!(taskbar_row_shown(&trial, RowId::ReplaceNow), Some(false));
        assert_eq!(taskbar_row_shown(&trial, RowId::Quit), None, "another page's row");
    }

    #[test]
    fn replace_now_waits_for_the_checklist_and_a_lock_or_no_note_holds_the_switch() {
        let missing = with(TaskbarFacts { state: TaskbarState::Flow, ..TaskbarFacts::default() });
        assert!(taskbar_held(&missing, RowId::ReplaceNow));
        assert!(!taskbar_held(&missing, RowId::TaskbarChecklist), "Add them answers");
        let ready = with(TaskbarFacts { state: TaskbarState::Flow, checklist_met: true, ..TaskbarFacts::default() });
        assert!(!taskbar_held(&ready, RowId::ReplaceNow));
        let locked = with(TaskbarFacts { locked: Some("[shell] replace = never".to_owned()), checklist_met: true, ..TaskbarFacts::default() });
        assert!(taskbar_held(&locked, RowId::ReplaceTaskbar) && taskbar_held(&locked, RowId::ReplaceNow));
        let english = Catalog::english();
        let help = taskbar_help(&locked, RowId::ReplaceTaskbar, english).expect("the lock's line");
        assert!(help.contains("[shell] replace = never"), "{help}");
        let no_note = with(TaskbarFacts { unavailable: true, ..TaskbarFacts::default() });
        assert!(taskbar_held(&no_note, RowId::ReplaceTaskbar));
        let kept = with(TaskbarFacts { state: TaskbarState::Kept, locked: Some("x".to_owned()), ..TaskbarFacts::default() });
        assert!(!taskbar_held(&kept, RowId::ReplaceTaskbar), "turning it off is never held");
    }

    #[test]
    fn what_changes_says_plainly_when_the_windows_taskbar_comes_back() {
        let flow = with(TaskbarFacts { state: TaskbarState::Flow, ..TaskbarFacts::default() });
        let words = taskbar_help(&flow, RowId::TaskbarChanges, Catalog::english()).expect("the list");
        for said in ["only while Hexway runs", "quits", "Task Manager", "crashes hard", "next start", "Settings", "explorer.exe"] {
            assert!(words.contains(said), "{said}: {words}");
        }
        let trial = with(TaskbarFacts { state: TaskbarState::Trial { seconds: 12, updated: true }, ..TaskbarFacts::default() });
        let help = taskbar_help(&trial, RowId::ReplaceTaskbar, Catalog::english()).expect("the countdown");
        assert!(help.starts_with("Windows was updated.") && help.contains("12 s"), "{help}");
        let beside = with(TaskbarFacts::default());
        assert_eq!(taskbar_help(&beside, RowId::ReplaceTaskbar, Catalog::english()), None, "the row's own help");
        let crashed = with(TaskbarFacts { unclean: true, ..TaskbarFacts::default() });
        let help = taskbar_help(&crashed, RowId::ReplaceTaskbar, Catalog::english()).expect("the crash line");
        assert!(help.contains("stopped unexpectedly"), "{help}");
    }

    #[test]
    fn search_finds_the_switch_never_a_step_of_the_flow() {
        let english = Catalog::english();
        let hits = search_rows("hide the windows taskbar now", english);
        assert!(hits.iter().all(|hit| hit.spec.id != RowId::ReplaceNow), "Replace now waits for the flow");
        let hits = search_rows("replace the windows taskbar", english);
        assert!(hits.iter().any(|hit| hit.spec.id == RowId::ReplaceTaskbar));
        assert!(hits.iter().all(|hit| hit.spec.id != RowId::KeepTaskbar && hit.spec.id != RowId::NotNow));
    }

    #[test]
    fn rows_that_say_hexway_changes_nothing_say_otherwise_while_it_holds_the_taskbar() {
        let english = Catalog::english();
        let held = with(TaskbarFacts { state: TaskbarState::Kept, ..TaskbarFacts::default() });
        for row in [RowId::Welcome, RowId::WindowsTaskbar, RowId::WayBack] {
            let help = taskbar_help(&held, row, english).expect("its own words while held");
            assert!(!help.contains("changes nothing") && !help.contains("never changed"), "{row:?}: {help}");
        }
        let beside = with(TaskbarFacts::default());
        assert_eq!(taskbar_help(&beside, RowId::Welcome, english), None, "beside it, the shipped words stand");
    }

    #[test]
    fn quitting_says_the_windows_taskbar_comes_back_only_while_hexway_holds_it() {
        let english = Catalog::english();
        let comes_back = "The Windows taskbar comes back.";
        let asked = |model: &SettingsModel| question_of(model, RowId::Quit, english);
        for beside in [TaskbarState::Beside, TaskbarState::Flow] {
            let (question, verb) = asked(&with(TaskbarFacts { state: beside, ..TaskbarFacts::default() }));
            assert!(!question.contains(comes_back), "{beside:?}: {question}");
            assert_eq!(verb, "Quit Hexway");
        }
        for held in [TaskbarState::Kept, TaskbarState::Trial { seconds: 4, updated: false }] {
            let (question, _) = asked(&with(TaskbarFacts { state: held, ..TaskbarFacts::default() }));
            assert!(question.starts_with("Quit Hexway?") && question.ends_with(comes_back), "{held:?}: {question}");
        }
        let running = SettingsModel { routine_running: true, ..with(TaskbarFacts { state: TaskbarState::Kept, ..TaskbarFacts::default() }) };
        let (question, _) = asked(&running);
        assert!(question.contains("A routine is running") && question.ends_with(comes_back), "{question}");
    }

    #[test]
    fn get_started_ends_with_a_way_to_the_windows_taskbar_page_after_the_way_back() {
        let rows: Vec<RowId> = page_rows(Page::GetStarted).iter().map(|row| row.id).collect();
        let at = |id| rows.iter().position(|row| *row == id).expect("on Get started");
        assert!(at(RowId::WayBack) < at(RowId::TaskbarPage) && at(RowId::TaskbarPage) < at(RowId::FinishGetStarted));
        let spec = page_rows(Page::GetStarted)[at(RowId::TaskbarPage)];
        assert!(matches!(spec.control, Control::Button(_)), "a link to the page, never a switch");
        let help = Catalog::english().text(spec.help.expect("its line"));
        assert!(help.starts_with("Later, Hexway can take the Windows taskbar's place"), "{help}");
    }
}
