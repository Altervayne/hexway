//! Hexway's languages: the bundled catalogs of text, the keys code looks text
//! up by, count forms, the language a setting or Windows picks, numbers in the
//! language's way, and the search fold shared by every list Hexway searches
//! or sorts. Pure std, no `unsafe`, no `windows`: `platform` supplies Windows'
//! language list, and the application hands the active catalog down.

// Submodules.
#[cfg(test)]
mod access_marks_tests;
mod bundled;
mod catalog;
mod catalog_build;
mod catalog_read;
#[cfg(test)]
mod catalog_tests;
#[cfg(test)]
mod copy_guard_tests;
#[cfg(test)]
mod english_golden_tests;
mod fold;
mod keys;
mod language;
mod number;
mod plural_rule;
mod pseudo;
#[cfg(test)]
mod source_lines_tests;
#[cfg(test)]
mod source_scan_tests;
mod template;

#[cfg(test)]
pub use bundled::PSEUDO_TAG;
pub use bundled::offered_languages;
pub use catalog::Catalog;
pub use fold::{folded_needle, folded_text, locate};
pub use keys::{AccessKey, PluralKey, TemplateKey, TextKey};
pub use language::{
    LanguageChoice, LanguageReason, canonical_tag, choose_language, is_language_tag,
};

// ##############
// # Line guard #
// ##############

#[cfg(test)]
mod tests {
    // Each file holds one part of the catalog machinery; the cap counts the
    // lines above a file's test module.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    #[test]
    fn every_locale_file_stays_within_the_line_cap() {
        crate::line_cap::assert_code_lines_within("src/locale", MAXIMUM_CODE_LINES_PER_FILE);
    }
}
