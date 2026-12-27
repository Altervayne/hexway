//! The language Hexway shows: the catalog `[region] language` names, or for
//! `auto` the first of Windows' preferred languages with one. A change swaps
//! the catalog in one turn: the bars, the run chip and Settings draw in the
//! new language from their next frame, Start and every menu close, and the
//! Settings window takes its new title. Nothing is written. On a first run, the
//! language Setup carried shows while the settings name none, until the
//! first-run file takes it or the person sets the language themselves.

// -- Crate Imports --
use super::AppState;
use crate::config::{LanguageSetting, SettingKey, StoreOperation};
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
    /// The language Setup carried for this first run, shown while the
    /// setting is `auto`.
    carried: Option<&'static str>,
}

impl Language {
    /// The language `setting` picks at startup, or the one Setup `carried`
    /// while the setting is `auto`.
    pub(super) fn new(setting: &LanguageSetting, carried: Option<&'static str>) -> Language {
        let windows = preferred_ui_languages();
        let choice = choose_language(setting.tag().or(carried), &windows);
        let mut language = Language {
            catalog: Catalog::bundled(choice.tag).unwrap_or_else(Catalog::english),
            choice,
            windows,
            following_windows: setting.tag().or(carried).is_none(),
            said_without_catalog: None,
            carried,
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

    /// The language Setup carried, handed over once: the first-run file
    /// takes it as the setting.
    pub(super) fn take_carried(&mut self) -> Option<&'static str> {
        self.carried.take()
    }

    /// A change that sets the language, `auto` and a reset included, ends
    /// the one Setup carried: the person's own choice stands from then on.
    pub(super) fn follow_choice(&mut self, operations: &[StoreOperation]) {
        if operations.iter().any(|operation| operation.names_setting(SettingKey::Language)) {
            self.carried = None;
        }
    }

    /// Choose again for `setting`. Returns whether the catalog changed.
    pub(super) fn choose(&mut self, setting: &LanguageSetting) -> bool {
        let tag = setting.tag().or(self.carried);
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
        self.follow_notch();
        self.refresh_world_clocks();
        self.refresh_next_events();
        self.sync_run_chip();
        self.retitle_settings_window();
        self.refresh_window_lists();
        self.refresh_settings_window();
        self.follow_update();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Language;
    use crate::config::{Edit, LanguageSetting, SettingKey, reset_operation};

    #[test]
    fn the_carried_language_shows_and_is_kept_while_the_setting_is_untouched() {
        let mut language = Language::new(&LanguageSetting::Auto, Some("fr"));
        assert_eq!(language.catalog.tag(), "fr");
        language.follow_choice(&[reset_operation(SettingKey::ClockSeconds)]);
        language.choose(&LanguageSetting::Auto);
        assert_eq!(language.catalog.tag(), "fr", "another setting leaves it");
        assert_eq!(language.take_carried(), Some("fr"), "the first-run file takes it");
        assert_eq!(language.take_carried(), None, "once");
    }

    #[test]
    fn the_person_s_own_choice_ends_the_carried_language_auto_included() {
        for chosen in [LanguageSetting::Auto, LanguageSetting::Tag("en".to_owned())] {
            let mut language = Language::new(&LanguageSetting::Auto, Some("fr"));
            language.follow_choice(&[Edit::Language(chosen.clone()).operation()]);
            language.choose(&chosen);
            assert_eq!(language.take_carried(), None, "{chosen:?}: nothing left to write at the end");
            assert_eq!(language.choice.tag, crate::locale::choose_language(chosen.tag(), &language.windows).tag);
        }
        let mut reset = Language::new(&LanguageSetting::Auto, Some("fr"));
        reset.follow_choice(&[reset_operation(SettingKey::Language)]);
        assert_eq!(reset.take_carried(), None, "a reset to Windows' language is a choice too");
    }
}
