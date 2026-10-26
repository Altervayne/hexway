//! The access key marks in every catalog: each `[winx]` label marks exactly
//! one key, every other text marks none, and a catalog lacking a `[winx]`
//! label takes English's quietly while any other missing key still says so.

// -- Crate Imports --
use super::bundled::{BUNDLED, PSEUDO_TAG};
use super::catalog::{Catalog, Value};
use super::catalog_build::build_catalog;
use super::catalog_read::read_catalog;
use super::keys::AccessKey;

/// The keys `value` marks, in order: the letter after each `&` that is not
/// half of `&&`, none for a mark with no letter after it.
fn marks(value: &str) -> Vec<Option<char>> {
    let mut found = Vec::new();
    let mut characters = value.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '&' {
            continue;
        }
        match characters.next() {
            Some('&') => {}
            Some(' ') | None => found.push(None),
            Some(letter) => found.push(Some(letter)),
        }
    }
    found
}

#[test]
fn every_access_label_marks_one_key_and_no_other_text_marks_any() {
    for (tag, source) in BUNDLED {
        let (raw, _) = read_catalog(source);
        for entry in &raw.entries {
            let found = marks(entry.value);
            match entry.key.starts_with("winx.") {
                true => assert!(
                    matches!(found.as_slice(), [Some(_)]),
                    "{tag} {}: {:?} marks {found:?}",
                    entry.key,
                    entry.value
                ),
                false => assert!(!entry.value.contains('&'), "{tag} {}: an & outside [winx]", entry.key),
            }
        }
    }
    // The pseudo-locale only accents them: a key after its label stays last.
    let pseudo = Catalog::bundled(PSEUDO_TAG).expect("generated");
    for entry in pseudo.entries.iter().filter(|entry| entry.key.starts_with("winx.")) {
        let Value::Single(template) = &entry.value else {
            panic!("{}: an access label has no count forms", entry.key);
        };
        let value = template.plain().unwrap_or_default();
        let found = marks(value);
        assert!(matches!(found.as_slice(), [Some(_)]), "{PSEUDO_TAG} {}: {found:?}", entry.key);
        let english = match Catalog::english().entry(&entry.key).map(|english| &english.value) {
            Some(Value::Single(english)) => english.plain().unwrap_or_default().chars().count(),
            _ => panic!("{}: not English's", entry.key),
        };
        assert_eq!(value.chars().count(), english, "{PSEUDO_TAG} {}: {value:?} grew", entry.key);
    }
}

#[test]
fn a_missing_access_label_takes_english_quietly_and_any_other_key_says_so() {
    let english_source = "[catalog]\nlanguage = en\nname = English\nplural = one\ndecimal = .\n\n[menu]\nopen = Open\n\n[winx]\nrun = &Run\n";
    let english = build_catalog(english_source, None).0.expect("reads");
    let source = "[catalog]\nlanguage = fr\nname = F\nplural = one_with_zero\ndecimal = ,\n";
    let (french, problems) = build_catalog(source, Some(&english));
    let french = french.expect("reads");
    assert_eq!(french.marked_label(AccessKey::new("winx.run")), "&Run");
    assert!(problems.merging.iter().any(|problem| problem.contains("menu.open")), "{:?}", problems.merging);
    assert!(problems.merging.iter().all(|problem| !problem.contains("winx.")), "{:?}", problems.merging);
}
