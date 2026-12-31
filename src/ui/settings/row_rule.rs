//! The rule for rows that depend on a state. A row is absent only when the
//! person's own choice reveals it in place (the glass card under the styles,
//! else on the same card), when it is an item of a list, when there is nothing
//! to choose between, when it seeds the ground the Colours page does not
//! preview, or on the first run alone. Every other row stays where it is: when
//! it cannot act now it draws dimmed with one reason and, where that changes elsewhere, a link
//! there; a group that waits on one thing says so once, atop its card. The
//! rows of a module not added are the exception: they go with its page, and
//! only a row about several modules stays, waiting for one of them.
//! Search finds a revealed row through the control that reveals it, with
//! the condition said.

// -- Crate Imports --
use crate::ui::settings::ring_page::ClickRow;
use super::copy;
use super::model::SettingsModel;
use super::pages::Page;
use super::rows::{LicenceRow, RowId};
use super::screen_rows::is_screen_row;
use super::taskbar_page::{TaskbarState, replaces};
use super::colours::{filling, glass_reason, glass_revealer, pictured, previewed_ground, solid_condition};
use crate::config::{AccountLayout, BarForm, BarModule, BarProfile, BarVisibility, ModuleSet, StartButtonMode};
use crate::locale::TextKey;
use crate::ui::copy::{HISTORY_NEEDS_A_MODULE, Phrase};

/// Why a row or a group waits, the page where that changes, and whether its
/// control waits too: a refused write leaves it live, to try again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct Reason {
    pub(in crate::ui) text: TextKey,
    pub(in crate::ui) link: Option<Page>,
    pub(in crate::ui) holds: bool,
}

/// A row waiting on a state, as it is drawn: its help the reason, ending
/// with a link to `link` when that changes elsewhere; dimmed, its control
/// disabled, while it `holds`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct Waits {
    pub(in crate::ui) link: Option<Page>,
    pub(in crate::ui) holds: bool,
}

/// The control that reveals a row, and what it takes, when that is said.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct Revealer {
    pub(in crate::ui) row: RowId,
    pub(in crate::ui) condition: Option<Phrase>,
}

/// Whether row `id` shows on `page` with the screen at `screen` selected.
pub(in crate::ui) fn row_shown(model: &SettingsModel, page: Page, screen: usize, id: RowId) -> bool {
    if revealer(model, screen, id).is_some() {
        return false;
    }
    let bar = model.screens.get(screen).map(|line| &line.bar);
    match id {
        // Nothing to choose between.
        RowId::NotConnected => !model.remembered.is_empty(),
        RowId::EdgeEverywhere => bar.is_some() && model.screens.len() > 1,
        RowId::Licence(LicenceRow::Source) => model.licences.source.is_some(),
        RowId::Updates | RowId::LookForUpdates => model.updates.is_some(),
        // The first run's own rows.
        RowId::StartEmpty => model.start_seed,
        RowId::Handover if page == Page::GetStarted => model.handover.is_some(),
        // Shown in the preview, as what the file brings calls for.
        RowId::ImportMode => model.import_preview.as_ref().is_some_and(|preview| preview.has_pages),
        RowId::ImportConfirm => model.import_preview.as_ref().is_some_and(|preview| preview.can_import),
        RowId::TaskbarChanges => model.taskbar.state == TaskbarState::Flow,
        RowId::HiveHotkeysEmpty => model.hive_hotkeys.is_empty(),
        // Windows' page for the key shows while Windows holds the key.
        RowId::PrintScreenWindows | RowId::ManageHistory | RowId::Board(_) => super::module_rows::shown(model, id),
        // A ground's own seeds show while the Colours page previews it.
        RowId::Seed(seed) => seed.ground().is_none_or(|ground| ground == previewed_ground(model)),
        id if is_screen_row(id) => bar.is_some(),
        _ => true,
    }
}

/// What reveals row `id` while it is hidden in place; `None` while it shows.
pub(in crate::ui) fn revealer(model: &SettingsModel, screen: usize, id: RowId) -> Option<Revealer> {
    let shows_when = |setting: TextKey, value: TextKey| {
        Some(Phrase::new(copy::SHOWS_WHEN).with_copy("setting", setting).with_copy("value", value))
    };
    if let Some(revealer) = glass_revealer(model, id) {
        return Some(revealer);
    }
    if let Some(row) = super::module_rows::revealed_by(model, id) {
        return Some(Revealer { row, condition: None });
    }
    let label = |words: copy::RowCopy| words.label.unwrap_or(words.group);
    let state = model.taskbar.state;
    let flow = matches!(id, RowId::TaskbarChecklist | RowId::ReplaceNow | RowId::NotNow);
    let trial = matches!(id, RowId::KeepTaskbar | RowId::BringTaskbarBack);
    // The flow shows before the taskbar is replaced, the trial's answers
    // only during the trial; either way the switch is where they unfold.
    let condition = match state {
        _ if trial && !matches!(state, TaskbarState::Trial { .. }) => Some(copy::SHOWS_DURING_TRIAL),
        TaskbarState::Beside if flow => Some(copy::SHOWS_WHILE_REPLACING),
        TaskbarState::Trial { .. } | TaskbarState::Kept if flow => Some(copy::SHOWS_BEFORE_REPLACING),
        _ => None,
    };
    if let Some(condition) = condition {
        return Some(Revealer { row: RowId::ReplaceTaskbar, condition: Some(Phrase::new(condition)) });
    }
    // The export's review and the import's preview open under their buttons.
    let review = matches!(id, RowId::ExportParts | RowId::ExportLines | RowId::ExportSave | RowId::ExportCancel);
    let preview = matches!(id, RowId::ImportLines | RowId::ImportMode | RowId::ImportConfirm | RowId::ImportCancel);
    if review && model.export_review.is_none() {
        return Some(Revealer { row: RowId::ExportSetup, condition: None });
    }
    if preview && model.import_preview.is_none() {
        return Some(Revealer { row: RowId::ImportSetup, condition: None });
    }
    // A picture reveals its fill, and a filling one its position.
    let look = &model.settings.look.start_button;
    let start_button = match id {
        RowId::StartButtonFill | RowId::StartButtonCrop if !pictured(look) => Some(RowId::StartButtonPicture),
        RowId::StartButtonCrop if !filling(look) => Some(RowId::StartButtonFill),
        _ => None,
    };
    if let Some(row) = start_button {
        return Some(Revealer { row, condition: None });
    }
    // The side button's switch reveals which one it is.
    if id == RowId::RingSideChoice && !super::ring_page::side_button_on(model) {
        return Some(Revealer { row: RowId::RingSideButton, condition: None });
    }
    // The click's switch reveals its keys and its button.
    if matches!(id, RowId::RingClick(ClickRow::Keys | ClickRow::Button)) && !super::ring_page::click_on(model) {
        return Some(Revealer { row: RowId::RingClick(ClickRow::Switch), condition: None });
    }
    // The notch reveals its picture's size.
    if id == RowId::NotchSize && model.settings.account.layout != AccountLayout::Notch {
        let condition = shows_when(label(copy::ACCOUNT_LAYOUT), copy::ACCOUNT_LAYOUT_CHOICES[4]);
        return Some(Revealer { row: RowId::AccountLayout, condition });
    }
    let bar = model.screens.get(screen).map(|line| &line.bar)?;
    let pop_out = if bar.is_dock_form() { bar.dock.hides } else { bar.pop_out.visibility == BarVisibility::PopOut };
    let (row, condition) = match id {
        RowId::RevealDelay | RowId::HideDelay | RowId::HiddenLook | RowId::CorridorOnLine | RowId::AttentionReveal
        | RowId::IslandsReveal | RowId::KeepStatusVisible
            if !pop_out && bar.is_dock_form() =>
        {
            (RowId::DockRoom, None)
        }
        RowId::RevealDelay | RowId::HideDelay | RowId::HiddenLook | RowId::CorridorOnLine | RowId::AttentionReveal
        | RowId::IslandsReveal | RowId::KeepStatusVisible
            if !pop_out =>
        {
            (RowId::ScreenVisibility, shows_when(label(copy::SCREEN_VISIBILITY), copy::VISIBILITY_CHOICES[1]))
        }
        RowId::IslandsReveal | RowId::KeepStatusVisible if bar.form != BarForm::Islands => {
            (RowId::ScreenForm, shows_when(label(copy::SCREEN_FORM), copy::SCREEN_FORM_CHOICES[2]))
        }
        RowId::ScreenModule(_) if bar.profile != BarProfile::Custom => {
            (RowId::ScreenContent, shows_when(label(copy::SCREEN_CONTENT), copy::CONTENT_NAMES[4]))
        }
        // The two are one setting, offered as the bar's edge calls for.
        RowId::ScreenThickness if !bar.shown_edge().is_horizontal() => (RowId::ScreenWidth, None),
        RowId::ScreenWidth if bar.shown_edge().is_horizontal() => (RowId::ScreenThickness, None),
        _ => return None,
    };
    Some(Revealer { row, condition })
}

/// Why row `id` waits now, said in its place, for the screen at `screen` on
/// the Screens page; `None` when it acts.
pub(in crate::ui) fn reason(model: &SettingsModel, page: Page, screen: usize, id: RowId) -> Option<Reason> {
    if super::dock_rows::waits_on_dock(model, screen, id) {
        let text = if super::dock_rows::needs_a_dock(id) { copy::NEEDS_A_DOCK } else { copy::NOT_USED_IN_DOCK };
        return Some(Reason { text, link: None, holds: true });
    }
    if let Some(reason) = super::alignment_rows::alignment_reason(model, screen, id) {
        return Some(reason);
    }
    if let Some(reason) = glass_reason(model, id) {
        return Some(reason);
    }
    if let Some(reason) = super::module_rows::reason(model, page, id) {
        return Some(reason);
    }
    if id == RowId::RingClick(ClickRow::Button) && let Some(text) = super::ring_page::click_warning(model) {
        return Some(Reason { text, link: None, holds: false });
    }
    // The history is kept for the modules that make something.
    if matches!(id, RowId::ScreenModule(BarModule::History) | RowId::ManageHistory)
        && !model.modules.added.shares(ModuleSet::WITH_HISTORY)
    {
        let link = (page != Page::Modules).then_some(Page::Modules);
        return Some(Reason { text: HISTORY_NEEDS_A_MODULE, link, holds: true });
    }
    let facts = &model.taskbar;
    let switch = match id {
        RowId::WinKeyStart => Some((&facts.win_key, facts.win_key_refused)),
        RowId::WinKeyShortcuts => Some((&facts.shortcuts, facts.shortcuts_refused)),
        _ => None,
    };
    let held = |text, link| Some(Reason { text, link, holds: true });
    match (id, switch) {
        (_, Some((super::WinKeySwitch::Locked(_), _))) => None,
        // Never writable here, the switch waits; refused once, it says so and
        // the next click tries again.
        (_, Some(_)) if facts.keys_unsaved => held(copy::KEYS_NOT_KEPT, None),
        (_, Some((_, true))) => Some(Reason { text: copy::KEYS_NOT_KEPT, link: None, holds: false }),
        (RowId::Handover, _) if model.handover.is_none() && page != Page::GetStarted => held(copy::NOTHING_TO_MOVE, None),
        (RowId::HiveHotkeysEmpty, _) => held(copy::HIVE_HOTKEYS_EMPTY, Some(Page::Hives)),
        (RowId::Uninstall, _) if !model.installed => held(copy::NOT_INSTALLED, None),
        (RowId::Licence(LicenceRow::Hexway), _) if model.licences.licence.is_none() => held(copy::NO_LICENCE_FILE, None),
        (RowId::Licence(LicenceRow::ThirdParty), _) if model.licences.third_party.is_none() => held(copy::NO_LICENCE_FILE, None),
        (RowId::TrayIcons, _) if model.calendar.tray.is_empty() && !replaces(model) => {
            held(copy::TRAY_BESIDE, Some(Page::Taskbar))
        }
        (RowId::Magnification, _) => super::dock_rows::magnification_rests(model).and_then(|text| held(text, None)),
        (RowId::DockRoom, _) => super::dock_rows::dock_cannot_hide(model).map(|text| Reason { text, link: None, holds: false }),
        (RowId::StartButtonUnderline, _) if model.settings.look.start_button.mode == StartButtonMode::Logo => {
            held(copy::START_BUTTON_UNDERLINE_LOGO, None)
        }
        _ => None,
    }
}

/// The one thing the group that opens with row `id` waits on, said atop its
/// card, with a link to its home when the card is shown elsewhere.
pub(in crate::ui) fn group_condition(model: &SettingsModel, page: Page, id: RowId) -> Option<Reason> {
    if let Some(note) = super::snap_rows::group_note(id).or_else(|| solid_condition(model, id)) {
        return Some(note);
    }
    if id != RowId::WinKeyStart || replaces(model) {
        return None;
    }
    Some(Reason {
        text: copy::WORKS_WHILE_REPLACING,
        link: (page != Page::Taskbar).then_some(Page::Taskbar),
        holds: false,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{group_condition, reason, revealer, row_shown};
    use crate::config::BarVisibility;
    use crate::ui::settings::copy;
    use crate::ui::settings::model::SettingsModel;
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::taskbar_page::{TaskbarFacts, TaskbarState};
    use crate::ui::settings::test_model::model_on_screens;

    fn model() -> SettingsModel {
        model_on_screens(&Default::default(), 1)
    }

    fn with_state(state: TaskbarState) -> SettingsModel {
        SettingsModel { taskbar: TaskbarFacts { state, ..TaskbarFacts::default() }, ..model() }
    }

    #[test]
    fn the_windows_key_group_shows_in_every_state_on_both_pages_and_waits_only_beside() {
        let states = [TaskbarState::Beside, TaskbarState::Flow, TaskbarState::Trial { seconds: 9, updated: false }, TaskbarState::Kept];
        for state in states {
            let model = with_state(state);
            for page in [Page::Taskbar, Page::Keyboard] {
                for row in [RowId::WinKeyStart, RowId::WinKeyShortcuts, RowId::LeaveWinKeyTo] {
                    assert!(row_shown(&model, page, 0, row), "{state:?} {page:?} {row:?}");
                }
                let waits = group_condition(&model, page, RowId::WinKeyStart);
                let replacing = matches!(state, TaskbarState::Trial { .. } | TaskbarState::Kept);
                assert_eq!(waits.is_none(), replacing, "{state:?}");
                assert_eq!(waits.and_then(|reason| reason.link), (page == Page::Keyboard && !replacing).then_some(Page::Taskbar));
            }
        }
        assert_eq!(group_condition(&model(), Page::Keyboard, RowId::LeaveWinKeyTo), None, "atop the card, once");
    }

    #[test]
    fn a_switch_state_ini_cannot_keep_says_so_unless_config_ini_locks_it() {
        let unsaved = SettingsModel { taskbar: TaskbarFacts { keys_unsaved: true, ..TaskbarFacts::default() }, ..model() };
        let never = reason(&unsaved, Page::Keyboard, 0, RowId::WinKeyStart).expect("never writable");
        assert_eq!((never.text, never.holds), (copy::KEYS_NOT_KEPT, true));
        let facts = TaskbarFacts { shortcuts_refused: true, ..TaskbarFacts::default() };
        let refused = SettingsModel { taskbar: facts, ..model() };
        let once = reason(&refused, Page::Taskbar, 0, RowId::WinKeyShortcuts).expect("refused once");
        assert_eq!((once.text, once.holds), (copy::KEYS_NOT_KEPT, false), "said, the switch still live");
        assert_eq!(reason(&refused, Page::Taskbar, 0, RowId::WinKeyStart), None, "only the refused row");
        assert_eq!(reason(&model(), Page::Keyboard, 0, RowId::WinKeyStart), None);
        let mut locked = unsaved.clone();
        locked.taskbar.win_key = crate::ui::settings::WinKeySwitch::Locked("[shell] win_key = never".to_owned());
        assert_eq!(reason(&locked, Page::Taskbar, 0, RowId::WinKeyStart), None, "the lock's line wins");
    }

    #[test]
    fn rows_vanish_only_by_the_rule_and_otherwise_wait_with_a_reason() {
        let model = model();
        assert!(!row_shown(&model, Page::GetStarted, 0, RowId::Handover), "the first run's own row");
        assert!(row_shown(&model, Page::Setup, 0, RowId::Handover), "Setup keeps it");
        assert_eq!(reason(&model, Page::Setup, 0, RowId::Handover).map(|reason| reason.text), Some(copy::NOTHING_TO_MOVE));
        let empty = reason(&model, Page::Keyboard, 0, RowId::HiveHotkeysEmpty).expect("an empty list says why");
        assert_eq!(empty.link, Some(Page::Hives));
        assert!(!row_shown(&model, Page::Screens, 0, RowId::EdgeEverywhere), "nothing to choose between with one screen");
        assert!(!row_shown(&model, Page::Screens, 0, RowId::RevealDelay), "revealed in place by Visibility");
    }

    #[test]
    fn a_row_about_several_modules_waits_while_none_of_them_is_added_and_leads_to_modules() {
        use crate::config::{BarModule, Module, ModuleSet};
        let mut model = model();
        let said = |model: &SettingsModel, page, row| reason(model, page, 0, row).map(|reason| (reason.link, reason.holds));
        let element = RowId::ScreenModule(BarModule::History);
        for module in [Module::Hexpick, Module::Hexsnap, Module::Hexspan] {
            model.modules.added = ModuleSet::NONE.with(module);
            assert_eq!(said(&model, Page::Screens, element), None, "{module:?} makes something to keep");
            assert_eq!(said(&model, Page::Modules, RowId::ManageHistory), None);
        }
        for added in [ModuleSet::NONE, ModuleSet::NONE.with(Module::Hexboard)] {
            model.modules.added = added;
            assert_eq!(said(&model, Page::Screens, element), Some((Some(Page::Modules), true)));
            assert_eq!(said(&model, Page::Modules, RowId::ManageHistory), Some((None, true)), "on Modules itself, no link");
            assert_eq!(said(&model, Page::Screens, RowId::ScreenModule(BarModule::Clock)), None);
        }
    }

    #[test]
    fn a_revealed_row_names_what_reveals_it_and_what_that_takes() {
        let model = model();
        let catalog = crate::locale::Catalog::english();
        let by = revealer(&model, 0, RowId::HideDelay).expect("hidden");
        assert_eq!(by.row, RowId::ScreenVisibility);
        assert_eq!(by.condition.map(|words| words.render(catalog)).as_deref(), Some("Shows when Visibility is Pop out"));
        let mut popped = model.clone();
        popped.screens[0].bar.pop_out.visibility = BarVisibility::PopOut;
        assert_eq!(revealer(&popped, 0, RowId::HideDelay), None, "shown");
        assert_eq!(revealer(&popped, 0, RowId::IslandsReveal).map(|by| by.row), Some(RowId::ScreenForm));
        assert_eq!(revealer(&model, 0, RowId::ScreenModule(crate::config::BarModule::Clock)).map(|by| by.row), Some(RowId::ScreenContent));
        let said = |model: &SettingsModel, row| {
            let by = revealer(model, 0, row)?;
            assert_eq!(by.row, RowId::ReplaceTaskbar, "{row:?} lands on the switch");
            by.condition.map(|words| words.render(catalog))
        };
        let trial = with_state(TaskbarState::Trial { seconds: 9, updated: false });
        for flow_row in [RowId::ReplaceNow, RowId::NotNow, RowId::TaskbarChecklist] {
            assert_eq!(said(&model, flow_row).as_deref(), Some("Shows while you replace the Windows taskbar"));
            assert_eq!(said(&with_state(TaskbarState::Flow), flow_row), None, "shown");
            for replacing in [trial.clone(), with_state(TaskbarState::Kept)] {
                assert_eq!(said(&replacing, flow_row).as_deref(), Some("Shows before Hexway replaces the Windows taskbar"));
            }
        }
        for trial_row in [RowId::KeepTaskbar, RowId::BringTaskbarBack] {
            for outside in [model.clone(), with_state(TaskbarState::Flow), with_state(TaskbarState::Kept)] {
                assert_eq!(said(&outside, trial_row).as_deref(), Some("Shows during the 15 s trial after Replace now"));
            }
            assert_eq!(said(&trial, trial_row), None, "shown during the trial");
        }
    }
}
