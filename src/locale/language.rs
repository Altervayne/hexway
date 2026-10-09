//! Which catalog runs: the language the settings name, or for `auto` the first
//! language in Windows' preferred list that has a catalog. A tag matches by
//! prefix, so `fr-CA` reaches `fr`, and a later `fr-ca` catalog would win
//! for it with no rule change. Nothing matched is English. The pseudo-locale
//! is reached only by naming it.

// -- Crate Imports --
use super::bundled::{BUNDLED, PSEUDO_TAG};

/// Why the language is the one it is, for the Language row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguageReason {
    /// The settings name a language that has a catalog.
    Chosen,
    /// The settings name a language with no catalog: English instead.
    ChosenWithoutCatalog,
    /// `auto`, and Windows lists a language with a catalog.
    FromWindows,
    /// `auto`, and no language Windows lists has one: English.
    WindowsNoneBundled,
}

/// The catalog to run, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageChoice {
    pub tag: &'static str,
    pub reason: LanguageReason,
}

/// `[A-Za-z]{2,3}` then `-` or `_` segments of `[A-Za-z0-9]{1,8}`.
pub fn is_language_tag(tag: &str) -> bool {
    let mut segments = tag.split(['-', '_']);
    let primary = segments.next().unwrap_or_default();
    (2..=3).contains(&primary.len())
        && primary.bytes().all(|byte| byte.is_ascii_alphabetic())
        && segments.all(|segment| {
            (1..=8).contains(&segment.len())
                && segment.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
}

/// A tag as Hexway writes it: lower case, joined by `-`.
pub fn canonical_tag(tag: &str) -> String {
    tag.to_ascii_lowercase().replace('_', "-")
}

/// `zh-Hant-TW` gives `zh-hant-tw`, `zh-hant`, `zh`.
fn prefixes(tag: &str) -> Vec<String> {
    let canonical = canonical_tag(tag);
    let mut prefixes = vec![canonical.clone()];
    let mut rest = canonical.as_str();
    while let Some(cut) = rest.rfind('-') {
        rest = &rest[..cut];
        prefixes.push(rest.to_owned());
    }
    prefixes
}

/// The first bundled catalog `tag` reaches by prefix.
fn bundled_match(tag: &str, pseudo_allowed: bool) -> Option<&'static str> {
    prefixes(tag).iter().find_map(|prefix| {
        if pseudo_allowed && prefix == PSEUDO_TAG {
            return Some(PSEUDO_TAG);
        }
        BUNDLED
            .iter()
            .map(|(bundled, _)| *bundled)
            .find(|bundled| bundled == prefix)
    })
}

/// The catalog for `setting` (`None` is `auto`), given Windows' preferred UI
/// languages in its order.
pub fn choose_language(setting: Option<&str>, windows_languages: &[String]) -> LanguageChoice {
    match setting {
        Some(tag) => match bundled_match(tag, true) {
            Some(tag) => LanguageChoice {
                tag,
                reason: LanguageReason::Chosen,
            },
            None => LanguageChoice {
                tag: "en",
                reason: LanguageReason::ChosenWithoutCatalog,
            },
        },
        None => match windows_languages
            .iter()
            .find_map(|language| bundled_match(language, false))
        {
            Some(tag) => LanguageChoice {
                tag,
                reason: LanguageReason::FromWindows,
            },
            None => LanguageChoice {
                tag: "en",
                reason: LanguageReason::WindowsNoneBundled,
            },
        },
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LanguageReason, choose_language, is_language_tag};

    fn windows(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|tag| (*tag).to_owned()).collect()
    }

    #[test]
    fn auto_walks_the_whole_windows_list_and_matches_by_prefix() {
        let choice = choose_language(None, &windows(&["de-DE", "fr-CA", "en-US"]));
        assert_eq!(
            (choice.tag, choice.reason),
            ("fr", LanguageReason::FromWindows)
        );
        let choice = choose_language(None, &windows(&["de-DE", "ja-JP"]));
        assert_eq!(
            (choice.tag, choice.reason),
            ("en", LanguageReason::WindowsNoneBundled)
        );
        assert_eq!(choose_language(None, &[]).tag, "en");
        assert_eq!(choose_language(None, &windows(&["qps-ploc"])).tag, "en");
    }

    #[test]
    fn a_named_language_without_a_catalog_runs_in_english() {
        let choice = choose_language(Some("de"), &windows(&["fr-FR"]));
        assert_eq!(
            (choice.tag, choice.reason),
            ("en", LanguageReason::ChosenWithoutCatalog)
        );
        assert_eq!(choose_language(Some("FR_be"), &[]).tag, "fr");
        assert_eq!(choose_language(Some("qps-ploc"), &[]).tag, "qps-ploc");
    }

    #[test]
    fn tags_read_by_their_grammar() {
        for good in ["en", "fr", "pt-BR", "zh_Hant_TW", "qps-ploc", "fil"] {
            assert!(is_language_tag(good), "{good}");
        }
        for bad in [
            "",
            "f",
            "fren",
            "fr-",
            "fr--ca",
            "fr-toolongsegment",
            "1r",
            "fr ca",
        ] {
            assert!(!is_language_tag(bad), "{bad}");
        }
    }
}
