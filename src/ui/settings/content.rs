//! A row's words as the model makes them: its label (a hive's name for a
//! hive's hotkey), its one line (its help, or the state line that stands in
//! for it: the `config.ini` line that locks it, a refusal, the reason it
//! waits), a refusal under it, and whether it offers a reset. A locked row
//! offers none: its value is `config.ini`'s. A general row some screen does
//! not follow names those screens before its help.

// -- Crate Imports --
use super::alignment_rows::cramped_on;
use super::dock_rows::waits_on_dock;
use super::copy;
use super::model::SettingsModel;
use super::page_words::{row_help, row_label};
use super::pages::Page;
use super::pictures::kept_by_hand;
use super::row_rule::{Reason, Waits, reason};
use super::rows::{RowId, RowSpec};
use super::screen_rows::inherits;
use super::screen_text::screen_words;
use super::style_rows::{locking_key, reset_of};
use crate::config::{BarKey, SettingKey};
use crate::locale::{Catalog, LanguageReason, choose_language};
use crate::ui::copy::{Phrase, list_text, not_added};

/// A row's words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct RowText {
    pub(in crate::ui) label: String,
    /// The help line, or the lock's line when `config.ini` sets the key.
    pub(in crate::ui) help: String,
    /// Before the help, the screens that keep a value of their own for the
    /// key: it ends with the action to the Screens page.
    pub(in crate::ui) lead: Option<String>,
    /// "Set in config.ini: [look] thickness = 40", when it is locked.
    pub(in crate::ui) lock: Option<String>,
    /// It waits on a state: it draws dimmed, its help the reason why.
    pub(in crate::ui) waits: Option<Waits>,
    /// A refusal under the row, said in the critical colour.
    pub(in crate::ui) note: Option<String>,
    /// On the Keyboard page, the state its shortcut is in.
    pub(in crate::ui) status: Option<super::shortcut_list::RowStatus>,
    pub(in crate::ui) resettable: bool,
    /// Its control answers nothing, though `config.ini` does not lock it.
    pub(in crate::ui) held: bool,
}

impl RowText {
    pub(in crate::ui) fn locked(&self) -> bool {
        self.lock.is_some()
    }

    /// Whether its control draws disabled and answers nothing.
    pub(in crate::ui) fn disabled(&self) -> bool {
        self.locked() || self.held
    }
}

/// The words `spec`'s row shows on `page`, with `note` when it is the row's;
/// while its shortcut is `recording`, its help says how. A Screens row speaks
/// for the screen at `screen` in the model.
pub(in crate::ui) fn row_text(
    model: &SettingsModel,
    spec: RowSpec,
    note: Option<(RowId, &Phrase)>,
    (recording, page, screen): (bool, Page, usize),
    catalog: &Catalog,
) -> RowText {
    let editor_words = super::editor::row_words(&model.editor, spec.id, catalog)
        .or_else(|| super::editor::hive_editor::row_words(model, spec.id, catalog))
        .or_else(|| super::shortcut_list::row_words(model, spec.id, catalog));
    let taskbar_words = super::taskbar_page::taskbar_help(model, spec.id, catalog).or_else(|| super::update_page::help(model, spec.id, catalog));
    let start_button_words = super::colours::start_button_help(model, spec.id, catalog);
    let label = match (spec.id, spec.label) {
        (RowId::HiveHotkey(index), _) if page != Page::Record => model
            .hive_hotkeys
            .get(index)
            .map_or_else(String::new, |hive| hive.name.clone()),
        (RowId::UserPreset(index), _) => user_preset_name(model, index, catalog),
        (RowId::Welcome, _) if super::taskbar_page::replaces(model) => catalog.text(copy::WELCOME_REPLACING).to_owned(),
        (RowId::TaskbarChecklist, _) if !model.taskbar.checklist_met => catalog.text(copy::CHECKLIST_WAITING).to_owned(),
        _ if editor_words.is_some() => editor_words.clone().map(|words| words.0).unwrap_or_default(),
        _ => row_label(&spec, catalog).unwrap_or_default(),
    };
    let screen_words = screen_words(model, screen, spec.id, catalog);
    let lock = locking_key(model, &spec)
        .map(|key| match model.settings.lock(key) {
            Some(line) => catalog.fill(copy::SET_IN_CONFIG_BY_LINE, [&line.text()]),
            None => catalog.text(copy::SET_IN_CONFIG).to_owned(),
        })
        .or(screen_words.lock);
    let text = |key| catalog.text(key).to_owned();
    let help = match (&lock, spec.id) {
        (None, _) if recording => text(copy::RECORDING_HELP),
        (None, _) if screen_words.help.is_some() => screen_words.help.unwrap_or_default(),
        (Some(_), RowId::Band) => band_lock(model, catalog),
        (Some(line), _) => line.clone(),
        (None, RowId::ConfigFile) if !model.config_file_exists => text(copy::NO_CONFIG_FILE),
        (None, RowId::Quit) if model.routine_running => text(copy::QUIT_HELP_ROUTINE_RUNNING),
        (None, RowId::Language) => language_help(model, catalog),
        (None, RowId::TerminalOpens) if super::terminal_row::terminal_help(model, catalog).is_some() => {
            super::terminal_row::terminal_help(model, catalog).unwrap_or_default()
        }
        (None, RowId::StartWithWindows) if model.start_with_windows.is_none() => {
            text(copy::START_WITH_WINDOWS_UNKNOWN)
        }
        (None, RowId::StartWithWindows) if model.start_with_windows_other => text(copy::START_WITH_WINDOWS_OTHER),
        (None, RowId::Handover) => super::get_started::handover_help(model, catalog),
        (None, _) if taskbar_words.is_some() => taskbar_words.unwrap_or_default(),
        (None, _) if super::module_rows::help(model, spec.id, catalog).is_some() => {
            super::module_rows::help(model, spec.id, catalog).unwrap_or_default()
        }
        (None, RowId::UserPreset(index)) => user_preset_help(model, index, catalog),
        (None, _) if start_button_words.is_some() => start_button_words.unwrap_or_default(),
        (None, _) if editor_words.is_some() => editor_words.map(|words| words.1).unwrap_or_default(),
        (None, _) => row_help(&spec, catalog).unwrap_or_default(),
    };
    // A centred bar too short to centre names its screens, and the Preset row
    // what was set by hand and stays; said as a state.
    // So is the module a shortcut in the list needs, when it is not added.
    let missing = (page == Page::Keyboard).then(|| super::shortcut_list::missing_module(model, spec.id)).flatten();
    let absent = missing.map(|module| not_added(module).render(catalog));
    let named = || absent.or_else(|| cramped_on(model, spec.id, catalog)).or_else(|| kept_by_hand(model, spec.id, catalog));
    let named = lock.is_none().then(named).flatten();
    let link = missing.and_then(Page::of_module);
    let stated = named.as_ref().map(|_| Reason { text: copy::CRAMPED_HERE, link, holds: missing.is_some() });
    let reason = lock.is_none().then(|| reason(model, page, screen, spec.id)).flatten().or(stated);
    let help = match (named, reason) {
        (Some(words), _) => words,
        (None, Some(reason)) => text(reason.text),
        (None, None) => help,
    };
    // One line at a time: a state line stands in for the help, never after
    // it, the strongest first: a lock on one screen, a refusal, then why the
    // net shows the bar, unless the row's own reason already says why.
    let state = match &lock {
        Some(_) => None,
        None => screen_lock_note(model, spec, catalog)
            .or_else(|| super::colours::colour_note(model, spec.id, catalog))
            .or(screen_words.net.filter(|_| reason.is_none())),
    };
    let help = state.unwrap_or(help);
    // An editor's record in use waits, dimmed, with the engine's reason.
    let in_use = lock.is_none().then(|| record_reason(model, spec.id, catalog)).flatten();
    let help = in_use.clone().unwrap_or(help);
    let resettable = lock.is_none()
        && !waits_on_dock(model, screen, spec.id)
        && (screen_words.resettable
            || (may_reset(spec)
                && reset_of(model, &spec).is_some_and(|(_, key)| model.away_from_default.contains(&key))));
    let lead = match lock {
        None => own_screens_note(model, spec, catalog),
        Some(_) => None,
    };
    RowText {
        label,
        help,
        lead,
        lock,
        waits: reason
            .map(|reason| Waits { link: reason.link, holds: reason.holds })
            .or(in_use.as_ref().map(|_| Waits { link: None, holds: true })),
        note: note
            .filter(|(row, _)| *row == spec.id)
            .map(|(_, words)| words.render(catalog)),
        status: super::shortcut_list::row_status(model, spec.id, page, catalog),
        resettable,
        held: screen_words.held
            || (spec.id == RowId::StartWithWindows && model.start_with_windows.is_none())
            || (spec.id == RowId::Handover && model.handover.is_some_and(|facts| facts.screens))
            || super::taskbar_page::taskbar_held(model, spec.id)
            || reason.is_some_and(|reason| reason.holds)
            || in_use.is_some(),
    }
}

/// Why an editor window's row waits: a record in use cannot be deleted.
fn record_reason(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<String> {
    super::editor::row_reason(&model.editor, id, catalog)
        .or_else(|| super::editor::hive_editor::row_reason(model, id, catalog))
}

/// A user preset's name: its own, else a numbered one.
pub(super) fn user_preset_name(model: &SettingsModel, index: usize, catalog: &Catalog) -> String {
    model
        .user_presets
        .get(index)
        .and_then(|preset| preset.name.clone())
        .unwrap_or_else(|| catalog.fill(copy::PRESET_NAMED, [&(index + 1).to_string()]))
}

/// A user preset's help: that it is in use, else the built-in it starts
/// from.
fn user_preset_help(model: &SettingsModel, index: usize, catalog: &Catalog) -> String {
    let Some(preset) = model.user_presets.get(index) else {
        return String::new();
    };
    if model.settings.look.user_preset.as_deref() == Some(preset.id.as_str()) {
        return catalog.text(copy::USER_PRESET_IN_USE).to_owned();
    }
    let base = super::values::preset_choice_name(preset.base);
    catalog.fill(copy::USER_PRESET_BASED, [catalog.text(base)])
}

/// The lines of the monitor sections that set `spec`'s key for a screen of
/// their own: the row still sets it for the other screens.
fn screen_lock_note(model: &SettingsModel, spec: RowSpec, catalog: &Catalog) -> Option<String> {
    let key = BarKey::inheriting(spec.key?)?;
    let lines: Vec<String> = model
        .bar_screens
        .iter()
        .filter_map(|screen| model.settings.screen_lock(key, screen))
        .map(|line| catalog.fill(copy::SET_IN_CONFIG_FOR_ONE_SCREEN, [&line.text()]))
        .collect();
    lines
        .into_iter()
        .reduce(|first, next| catalog.fill(copy::THEN, [&first, &next]))
}

/// The screens whose bars keep a value of their own for `spec`'s key,
/// connected or remembered, as the note before its help names them.
fn own_screens_note(model: &SettingsModel, spec: RowSpec, catalog: &Catalog) -> Option<String> {
    let note = match spec.key? {
        SettingKey::Thickness | SettingKey::Width => copy::NOTE_OWN_SIZE,
        SettingKey::Form => copy::NOTE_OWN_FORM,
        _ => return None,
    };
    let names = own_screens(model, BarKey::inheriting(spec.key?)?, catalog);
    (!names.is_empty()).then(|| catalog.count(note, names.len(), [&list_text(&names, catalog)]))
}

/// The screens whose bars keep a value of their own for `key`, by name, the
/// connected ones first.
pub(super) fn own_screens(model: &SettingsModel, key: BarKey, catalog: &Catalog) -> Vec<String> {
    let connected = model
        .screens
        .iter()
        .filter(|line| line.written.sets(key))
        .map(|line| catalog.fill(copy::DISPLAY, [&line.number.to_string()]));
    let remembered = model
        .remembered
        .iter()
        .filter(|screen| screen.written.sets(key))
        .map(|screen| {
            screen
                .name
                .clone()
                .unwrap_or_else(|| catalog.text(copy::SOME_SCREEN).to_owned())
        });
    connected.chain(remembered).collect()
}

/// Whether `spec`'s row can ever offer a reset: it writes a key of its own,
/// or it is a screen row that can keep a value of its own over the general
/// one. A details checkbox shares its key, the custom accent shares the
/// accent's, the Start button's glyph and letters share its picture's, and
/// its fill shares what it shows; its position resets from its own action.
pub(in crate::ui) fn may_reset(spec: RowSpec) -> bool {
    let shares_key = matches!(
        spec.id,
        RowId::Detail(_)
            | RowId::CustomAccent
            | RowId::StartButtonGlyphs
            | RowId::StartButtonLetters
            | RowId::StartButtonFill
            | RowId::StartButtonCrop
    );
    (spec.key.is_some() && !shares_key)
        || inherits(spec.id)
}

/// The band row's help while `config.ini` sets the band.
fn band_lock(model: &SettingsModel, catalog: &Catalog) -> String {
    match model.settings.lock(SettingKey::StartSideItems) {
        Some(line) => catalog.fill(copy::BAND_SET_IN_CONFIG_BY_LINE, [&line.text()]),
        None => catalog.text(copy::BAND_SET_IN_CONFIG).to_owned(),
    }
}

/// The Language row's help: what it is for, or that the language it names
/// has no translation and shows in English.
fn language_help(model: &SettingsModel, catalog: &Catalog) -> String {
    match model.settings.language.tag() {
        Some(tag)
            if choose_language(Some(tag), &[]).reason == LanguageReason::ChosenWithoutCatalog =>
        {
            catalog.fill(copy::LANGUAGE_CHOSEN_WITHOUT_CATALOG, [tag])
        }
        _ => copy::LANGUAGE
            .help
            .map(|help| catalog.text(help).to_owned())
            .unwrap_or_default(),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::row_text;
    use crate::config::{BarKeys, ConfigFile, reload_config_file};
    use crate::locale::Catalog;
    use crate::ui::copy::list_text;
    use crate::ui::settings::copy;
    use crate::ui::settings::model::RememberedScreen;
    use crate::ui::settings::rows::{RowId, spec_of};
    use crate::ui::settings::test_model::{SCREEN, model_on_screens, model_with};

    #[test]
    fn a_monitor_section_key_names_its_line_and_leaves_the_row_open() {
        let text = format!("[{SCREEN}]\nform = islands\n");
        let config = reload_config_file(Some(text.as_bytes())).expect("the file reads");
        let model = model_with(&config);
        let english = crate::locale::Catalog::english();
        let form = row_text(
            &model,
            spec_of(RowId::Form).expect("a row"),
            None,
            (false, crate::ui::settings::pages::Page::Screens, 0),
            english,
        );
        assert!(!form.locked());
        assert!(form.help.contains("form = islands"), "{}", form.help);
        let width = row_text(
            &model,
            spec_of(RowId::Width).expect("a row"),
            None,
            (false, crate::ui::settings::pages::Page::Screens, 0),
            english,
        );
        assert!(!width.help.contains("islands"));
    }

    #[test]
    fn a_general_row_names_first_the_screens_that_keep_their_own_value() {
        let mut model = model_on_screens(&ConfigFile::default(), 2);
        model.screens[1].written.thickness_logical_pixels = Some(48.0);
        model.remembered = vec![RememberedScreen {
            record: "1".to_owned(),
            name: Some("DELL U2720Q".to_owned()),
            profile: None,
            edge: None,
            written: BarKeys {
                thickness_logical_pixels: Some(32.0),
                ..BarKeys::default()
            },
        }];
        let english = Catalog::english();
        let text = |id| {
            row_text(
                &model,
                spec_of(id).expect("a row"),
                None,
                (false, crate::ui::settings::pages::Page::Screens, 0),
                english,
            )
        };
        let names = [english.fill(copy::DISPLAY, ["2"]), "DELL U2720Q".to_owned()];
        let note = english.count(copy::NOTE_OWN_SIZE, 2, [&list_text(&names, english)]);
        assert_eq!(text(RowId::Thickness).lead, Some(note));
        assert_eq!(text(RowId::Form).lead, None);
    }

    #[test]
    fn a_row_says_one_line_the_strongest_first_never_two_joined() {
        use crate::config::{AccentRefusal, RefusedAccent};
        use crate::ui::settings::pages::Page;
        let english = Catalog::english();
        let help = |model: &crate::ui::settings::model::SettingsModel, row, page| {
            row_text(model, spec_of(row).expect("a row"), None, (false, page, 0), english).help
        };
        let own = |row| english.text(spec_of(row).and_then(|spec| spec.help).expect("a help")).to_owned();
        // A lock stands in for the help.
        let config = reload_config_file(Some(b"[look]
thickness = 40
")).expect("the file reads");
        let locked = help(&model_with(&config), RowId::Thickness, Page::Appearance);
        assert!(locked.contains("thickness = 40") && !locked.contains(&own(RowId::Thickness)), "{locked}");
        // A refusal stands in for the help.
        let mut refused = model_with(&ConfigFile::default());
        let asked = refused.settings.look.accent;
        refused.settings.look.accent_refused = Some(RefusedAccent { asked, reason: AccentRefusal::TooFaint });
        let line = help(&refused, RowId::Accent, Page::Appearance);
        let note = crate::ui::settings::colours::colour_note(&refused, RowId::Accent, english);
        assert_eq!(Some(line.as_str()), note.as_deref());
        assert!(!line.contains(&own(RowId::Accent)), "{line}");
        // A reason stands in for the help.
        let waiting = help(&model_with(&ConfigFile::default()), RowId::Handover, Page::Setup);
        assert_eq!(waiting, english.text(copy::NOTHING_TO_MOVE));
    }
}
