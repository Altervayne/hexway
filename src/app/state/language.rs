//! The language Hexway shows: the catalog `[region] language` names, or for
//! `auto` the first of Windows' preferred languages with one. A change swaps
//! the catalog in one turn: the bars, the run chip and Settings draw in the
//! new language from their next frame, Start and every menu close, and the
//! Settings window takes its new title. Nothing is written.

// -- Crate Imports --
use super::AppState;
use crate::config::LanguageSetting;
use crate::locale::{Catalog, LanguageChoice, LanguageReason, choose_language};
use crate::platform::preferred_ui_languages;

/// The active catalog, and Windows' preferred languages it was chosen from.
pub(super) struct Language {
    pub(super) catalog: &'static Catalog,
    pub(super) choice: LanguageChoice,
    /// Read at startup, and again each time the setting turns to `auto`:
    /// Windows applies a change of its own at the next sign-in.
    windows: Vec<String>,
    following_windows: bool,
    /// The tag with no catalog last said on the error stream, so it is said
    /// once.
    said_without_catalog: Option<String>,
}

impl Language {
    /// The language `setting` picks at startup.
    pub(super) fn new(setting: &LanguageSetting) -> Language {
        let windows = preferred_ui_languages();
        let choice = choose_language(setting.tag(), &windows);
        let mut language = Language {
            catalog: Catalog::bundled(choice.tag).unwrap_or_else(Catalog::english),
            choice,
            windows,
            following_windows: setting.tag().is_none(),
            said_without_catalog: None,
        };
        language.say_without_catalog(setting);
        language
    }

    /// Say once on the error stream that the tag `setting` names has no
    /// catalog, so Hexway shows English.
    fn say_without_catalog(&mut self, setting: &LanguageSetting) {
        let tag = setting
            .tag()
            .filter(|_| self.choice.reason == LanguageReason::ChosenWithoutCatalog);
        if tag.is_some() && tag != self.said_without_catalog.as_deref() {
            let tag = tag.unwrap_or_default();
            eprintln!("hexway: Hexway has no {tag} text; it shows English");
        }
        self.said_without_catalog = tag.map(str::to_owned);
    }

    /// Choose again for `setting`. Returns whether the catalog changed.
    pub(super) fn choose(&mut self, setting: &LanguageSetting) -> bool {
        let tag = setting.tag();
        if tag.is_none() && !self.following_windows {
            self.windows = preferred_ui_languages();
        }
        self.following_windows = tag.is_none();
        let choice = choose_language(tag, &self.windows);
        let catalog = Catalog::bundled(choice.tag).unwrap_or_else(Catalog::english);
        self.choice = choice;
        self.say_without_catalog(setting);
        let changed = !std::ptr::eq(catalog, self.catalog);
        self.catalog = catalog;
        changed
    }

    /// The language `auto` shows, in its own name.
    pub(super) fn windows_choice_name(&self) -> String {
        let tag = choose_language(None, &self.windows).tag;
        Catalog::bundled(tag)
            .unwrap_or_else(Catalog::english)
            .name()
            .to_owned()
    }
}

impl AppState {
    /// The catalog everything draws in now.
    pub(super) fn catalog(&self) -> &'static Catalog {
        self.language.catalog
    }

    /// Follow the language the settings resolve to, swapping the catalog in
    /// this turn when it changed; the world clocks and the next event take
    /// their names in it at once, not at the next minute.
    pub(super) fn apply_language(&mut self) {
        if !self.language.choose(&self.settings.effective.language) {
            return;
        }
        let catalog = self.catalog();
        self.hide_start_now();
        self.close_flyout(false);
        self.close_status_flyout(false);
        for bar_instance in &mut self.bars {
            bar_instance.bar.set_catalog(catalog);
            bar_instance.handle.invalidate_all();
        }
        self.refresh_world_clocks();
        self.refresh_next_events();
        self.sync_run_chip();
        self.retitle_settings_window();
        self.refresh_window_lists();
        self.refresh_settings_window();
    }
}
