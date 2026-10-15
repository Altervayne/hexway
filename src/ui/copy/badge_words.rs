//! The words an app's progress reads in under a window's title on its
//! preview card and at the end of a window's row: its percent, paused at it,
//! an error, or still working when it has no length. The percent is rounded
//! and reads 100 only once the progress is complete.

// -- Crate Imports --
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::ui::bar::{LaneState, ProgressShown, progress_percent};

pub const PROGRESS_PERCENT: TemplateKey<1> = TemplateKey::new("preview.progress", ["value"]);
pub const PROGRESS_PAUSED: TemplateKey<1> = TemplateKey::new("preview.progress_paused", ["value"]);
pub const PROGRESS_ERROR: TextKey = TextKey::new("preview.progress_error");
pub const PROGRESS_WORKING: TextKey = TextKey::new("preview.progress_working");

/// The words `progress` reads in, in `catalog`'s language.
pub fn progress_words(progress: ProgressShown, catalog: &Catalog) -> String {
    let percent = progress_percent(progress.value.unwrap_or(0)).to_string();
    match progress.state {
        LaneState::Normal => catalog.fill(PROGRESS_PERCENT, [&percent]),
        LaneState::Paused => catalog.fill(PROGRESS_PAUSED, [&percent]),
        LaneState::Error => catalog.text(PROGRESS_ERROR).to_owned(),
        LaneState::Unknown => catalog.text(PROGRESS_WORKING).to_owned(),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::progress_words;
    use crate::locale::Catalog;
    use crate::ui::bar::{LaneState, ProgressShown};

    fn words(state: LaneState, value: Option<u16>, catalog: &Catalog) -> String {
        progress_words(ProgressShown { state, value }, catalog)
    }

    #[test]
    fn each_state_reads_its_own_words_in_english() {
        let english = Catalog::english();
        assert_eq!(words(LaneState::Normal, Some(19660), english), "30%");
        assert_eq!(words(LaneState::Normal, Some(65534), english), "99%");
        assert_eq!(words(LaneState::Normal, Some(65535), english), "100%");
        assert_eq!(words(LaneState::Normal, None, english), "0%");
        assert_eq!(words(LaneState::Paused, Some(27525), english), "Paused at 42%");
        assert_eq!(words(LaneState::Error, Some(27525), english), "Error");
        assert_eq!(words(LaneState::Unknown, None, english), "Working...");
    }

    #[test]
    fn french_binds_the_percent_to_its_number() {
        let french = Catalog::bundled("fr").expect("the French catalog");
        assert_eq!(words(LaneState::Normal, Some(19660), french), "30\u{a0}%");
        assert_eq!(words(LaneState::Paused, Some(27525), french), "En pause \u{e0} 42\u{a0}%");
        assert_eq!(words(LaneState::Error, None, french), "Erreur");
        assert_eq!(words(LaneState::Unknown, None, french), "En cours...");
    }
}
