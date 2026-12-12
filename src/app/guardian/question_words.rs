//! The words of a guardian's question about a hang, in the language its
//! Hexway shows: the language `config.ini` sets, else `settings.ini`'s, else
//! on a first run the one Setup carried, else the first of Windows'
//! languages Hexway has text for. Both files are only read, at the moment
//! the question is asked, never while the guardian only watches.

// -- Crate Imports --
use crate::app::carried_language::carried_language;
use crate::config::{self, LanguageSetting, StoreSource};
use crate::locale::{Catalog, choose_language};
use crate::platform::{QuestionWords, preferred_ui_languages};
use crate::ui::settings_copy as copy;

/// The question's words in Hexway's language.
pub(super) fn question_words() -> QuestionWords {
    words_in(hexway_catalog())
}

/// The question's words in `catalog`'s language.
fn words_in(catalog: &Catalog) -> QuestionWords {
    QuestionWords {
        title: "Hexway".to_owned(),
        question: catalog.text(copy::HANG_QUESTION).to_owned(),
        end: catalog.text(copy::HANG_END).to_owned(),
        wait: catalog.text(copy::HANG_WAIT).to_owned(),
    }
}

/// The catalog Hexway shows, as its start chooses it.
fn hexway_catalog() -> &'static Catalog {
    let from_config = config::default_config_path().and_then(|path| config::load(&path).0.look.language);
    let session = config::read_settings_only(config::default_settings_paths().as_ref());
    let setting = from_config.or_else(|| session.store().look().language.clone());
    let first_run = session.store().source() == StoreSource::Absent;
    let carried = if first_run { carried_language() } else { None };
    let tag = setting.as_ref().and_then(LanguageSetting::tag).or(carried);
    let choice = choose_language(tag, &preferred_ui_languages());
    Catalog::bundled(choice.tag).unwrap_or_else(Catalog::english)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::words_in;
    use crate::locale::Catalog;

    #[test]
    fn the_question_reads_in_the_catalog_s_language() {
        let english = words_in(Catalog::english());
        assert_eq!(english.question, "Hexway is not responding. End it and bring back the Windows taskbar?");
        assert_eq!((english.end.as_str(), english.wait.as_str()), ("End", "Wait"));
        let french = words_in(Catalog::bundled("fr").expect("bundled"));
        assert_ne!(french.question, english.question, "translated");
        assert_eq!(french.title, "Hexway");
    }
}
