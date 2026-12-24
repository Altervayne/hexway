//! The catalogs built into the executable. Adding a language is a new file in
//! `locales/` and one line here; the catalog tests then name whatever it
//! still lacks.

/// Each bundled catalog's tag and text. English comes first: it is the one
/// every other catalog is merged over. A `static`: a `const` puts the texts in
/// the executable once for each part of the program that names it.
pub(super) static BUNDLED: [(&str, &str); 2] = [
    ("en", include_str!("../../locales/en.txt")),
    ("fr", include_str!("../../locales/fr.txt")),
];

/// The pseudo-locale's tag, the one Windows reserves for pseudo-localization:
/// generated from English, never offered, chosen only by naming it.
pub const PSEUDO_TAG: &str = "qps-ploc";

/// The tags the Language row offers, in order.
pub fn offered_languages() -> impl Iterator<Item = &'static str> {
    BUNDLED.iter().map(|(tag, _)| *tag)
}
