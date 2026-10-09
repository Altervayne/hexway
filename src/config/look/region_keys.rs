//! `[region] language`: the language Hexway shows, `auto` to follow Windows'
//! preferred languages or a language tag. Its own section, not `[look]`, so
//! a preset, Reset Appearance or a shared look never changes it. A well-formed
//! tag with no catalog is not invalid: it runs in English and the Language
//! row says so.

// -- Crate Imports --
use super::look_keys::{LayerSource, LookLayer};
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::values::{read_value, report_unknown_keys};
use crate::locale::{canonical_tag, is_language_tag};

pub(in crate::config) const SECTION_REGION: &str = "region";
pub(in crate::config) const KEY_LANGUAGE: &str = "language";
const AUTO: &str = "auto";
const EXPECTED_LANGUAGE: &str = "auto or a language tag such as fr";

/// The language setting.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum LanguageSetting {
    /// Windows' preferred languages, the first with a catalog.
    #[default]
    Auto,
    /// A language tag, lower case, joined by `-`.
    Tag(String),
}

impl LanguageSetting {
    /// The value as Hexway writes it.
    pub fn token(&self) -> &str {
        match self {
            LanguageSetting::Auto => AUTO,
            LanguageSetting::Tag(tag) => tag,
        }
    }

    /// The tag, or `None` for `auto`.
    pub fn tag(&self) -> Option<&str> {
        match self {
            LanguageSetting::Auto => None,
            LanguageSetting::Tag(tag) => Some(tag),
        }
    }
}

/// `auto`, or a language tag as the locale reads one.
pub(in crate::config) fn parse_language(raw_value: &str) -> Result<LanguageSetting, &'static str> {
    if raw_value.eq_ignore_ascii_case(AUTO) {
        Ok(LanguageSetting::Auto)
    } else if is_language_tag(raw_value) {
        Ok(LanguageSetting::Tag(canonical_tag(raw_value)))
    } else {
        Err(EXPECTED_LANGUAGE)
    }
}

/// Read the `[region]` section into a layer.
pub(in crate::config) fn read_region_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut LookLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, &[KEY_LANGUAGE], diagnostics);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or auto",
        LayerSource::SettingsFile => AUTO,
    };
    layer.language = read_value(section, KEY_LANGUAGE, parse_language, fallback, diagnostics)
        .map(|(language, _)| language);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LanguageSetting, parse_language};
    use crate::config::{reload_config_file, store_from_text};

    #[test]
    fn a_language_reads_as_auto_or_a_canonical_tag() {
        assert_eq!(parse_language("AUTO"), Ok(LanguageSetting::Auto));
        assert_eq!(
            parse_language("fr"),
            Ok(LanguageSetting::Tag("fr".to_owned()))
        );
        assert_eq!(
            parse_language("pt_BR"),
            Ok(LanguageSetting::Tag("pt-br".to_owned()))
        );
        assert!(parse_language("french!").is_err());
        assert!(parse_language("f").is_err());
    }

    #[test]
    fn both_files_read_the_region_and_a_malformed_tag_is_left_out() {
        let store = store_from_text("[region]\nlanguage = fr\n");
        assert_eq!(
            store.look().language,
            Some(LanguageSetting::Tag("fr".to_owned()))
        );
        let config = reload_config_file(Some(b"[Region]\nlanguage = de\n")).expect("reads");
        assert_eq!(
            config.look.language,
            Some(LanguageSetting::Tag("de".to_owned()))
        );
        let config = reload_config_file(Some(b"[region]\nlanguage = ???\n")).expect("reads");
        assert_eq!(config.look.language, None);
    }
}
