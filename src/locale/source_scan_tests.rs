//! The code's keys checked against `locales/en.txt` by reading the source:
//! every key a `TextKey`, `TemplateKey`, `PluralKey` or `AccessKey` declares
//! exists in English with that kind and those placeholders (an `AccessKey`
//! only in `[winx]`, and only it there), and every English key is declared;
//! every phrase value names a placeholder some key declares; and the source
//! stays ASCII.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::catalog::{Catalog, Value};
use super::catalog_build::without_count;

/// One key the source declares.
#[derive(Debug)]
struct Declared {
    file: String,
    kind: &'static str,
    key: String,
    names: Vec<String>,
}

const KINDS: [&str; 4] = ["TextKey", "TemplateKey", "PluralKey", "AccessKey"];

fn rust_files(directory: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).expect("source directory is readable") {
        let path = entry.expect("readable entry").path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

pub(super) fn source_files() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    files
        .into_iter()
        .map(|path| {
            let shown = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .display()
                .to_string()
                .replace('\\', "/");
            (
                shown,
                std::fs::read_to_string(&path).expect("source file is readable"),
            )
        })
        .collect()
}

/// A string literal at the start of `text`, after whitespace, and the rest.
fn literal(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_start().strip_prefix('"')?;
    let close = text.find('"')?;
    Some((&text[..close], &text[close + 1..]))
}

/// Every constructor call in `contents`. A call whose arguments are not
/// literals is a failure: the scan could not check it.
fn declared_in(file: &str, contents: &str) -> Vec<Declared> {
    let mut declared = Vec::new();
    for kind in KINDS {
        let call = format!("{kind}::new(");
        for (index, _) in contents.match_indices(&call) {
            let after = &contents[index + call.len()..];
            let (key, mut rest) = literal(after)
                .unwrap_or_else(|| panic!("{file}: a {kind} whose key is not a literal"));
            let mut names = Vec::new();
            if !matches!(kind, "TextKey" | "AccessKey") {
                rest = rest
                    .trim_start()
                    .strip_prefix(',')
                    .expect("a names array")
                    .trim_start();
                rest = rest
                    .strip_prefix('[')
                    .unwrap_or_else(|| panic!("{file}: {key}: names are not a literal array"));
                loop {
                    rest = rest.trim_start();
                    if let Some(after) = rest.strip_prefix(']') {
                        rest = after;
                        break;
                    }
                    let (name, after) = literal(rest)
                        .unwrap_or_else(|| panic!("{file}: {key}: a name that is not a literal"));
                    names.push(name.to_owned());
                    rest = after.trim_start().strip_prefix(',').unwrap_or(after);
                }
            }
            let _ = rest;
            declared.push(Declared {
                file: file.to_owned(),
                kind,
                key: key.to_owned(),
                names,
            });
        }
    }
    declared
}

fn every_declared_key() -> Vec<Declared> {
    source_files()
        .iter()
        .filter(|(file, _)| {
            !file.ends_with("locale/source_scan_tests.rs")
                && !file.ends_with("locale/catalog_tests.rs")
        })
        .flat_map(|(file, contents)| declared_in(file, contents))
        .collect()
}

#[test]
fn every_key_the_code_declares_is_in_english() {
    let english = Catalog::english();
    for declared in every_declared_key() {
        let Declared {
            file,
            kind,
            key,
            names,
        } = &declared;
        let entry = english
            .entry(key)
            .unwrap_or_else(|| panic!("{file}: {key} is not in locales/en.txt"));
        let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
        names.sort_unstable();
        // A `[winx]` label is read as an access label, its mark never as text.
        let winx = key.starts_with("winx.");
        match (*kind, &entry.value) {
            ("TextKey", Value::Single(template)) if !winx => {
                assert!(
                    template.plain().is_some(),
                    "{file}: {key} has placeholders; it is not text"
                );
            }
            ("AccessKey", Value::Single(template)) if winx => {
                assert!(template.plain().is_some(), "{file}: {key} has placeholders; it is a label");
            }
            ("TemplateKey", Value::Single(template)) => {
                assert_eq!(
                    template.placeholders(),
                    names,
                    "{file}: {key}'s declared names"
                );
            }
            ("PluralKey", Value::Counted { .. }) => {
                assert_eq!(
                    entry.value.placeholders_without_count(),
                    names,
                    "{file}: {key}'s declared names"
                );
            }
            ("PluralKey", Value::Single(template))
                if template.placeholders().contains(&"count") =>
            {
                assert_eq!(
                    without_count(template.placeholders()),
                    names,
                    "{file}: {key}'s declared names"
                );
            }
            _ => panic!("{file}: {key} is declared a {kind} but is not one in en.txt"),
        }
    }
}

#[test]
fn english_has_no_key_the_code_does_not_declare() {
    let declared = every_declared_key();
    for key in Catalog::english().keys() {
        assert!(
            declared.iter().any(|declared| declared.key == key),
            "locales/en.txt: {key} is declared nowhere in the code"
        );
    }
}

#[test]
fn every_source_file_is_ascii() {
    for (file, contents) in source_files() {
        if let Some((index, line)) = contents
            .lines()
            .enumerate()
            .find(|(_, line)| !line.is_ascii())
        {
            panic!("{file} line {}: not ASCII: {line}", index + 1);
        }
    }
}

#[test]
fn every_phrase_value_names_a_declared_placeholder() {
    let declared: Vec<String> = every_declared_key()
        .into_iter()
        .flat_map(|declared| declared.names)
        .collect();
    for (file, contents) in source_files() {
        if file.starts_with("src/locale/") {
            continue;
        }
        for (number, line) in contents.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for (at, _) in line.match_indices(".with") {
                let rest = &line[at + ".with".len()..];
                let rest = rest.trim_start_matches(|character: char| {
                    character == '_' || character.is_ascii_lowercase()
                });
                let Some(name) = rest
                    .strip_prefix("(\"")
                    .and_then(|rest| rest.split('"').next())
                else {
                    continue;
                };
                assert!(
                    declared.iter().any(|known| known == name),
                    "{file} line {}: no key declares {{{name}}}",
                    number + 1
                );
            }
        }
    }
}
