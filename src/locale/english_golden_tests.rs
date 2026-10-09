//! English pinned word for word: every key, every count form included,
//! rendered with its placeholders as written and checked against
//! `english_golden.txt`. A change to English is a change to that file too, so
//! it shows in review as the words a person reads, never only as a key.

// -- Crate Imports --
use super::catalog::{Catalog, Value};

/// The checked-in English, one line per form.
const GOLDEN: &str = include_str!("english_golden.txt");

/// Every English form as a line: `key = text`, `key[form] = text`.
fn english_lines() -> Vec<String> {
    let as_written = |template: &super::template::Template| template.render(|_| None);
    let mut lines = Vec::new();
    for entry in &Catalog::english().entries {
        match &entry.value {
            Value::Single(template) => {
                lines.push(format!("{} = {}", entry.key, as_written(template)));
            }
            Value::Counted { forms, exact, .. } => {
                for (number, template) in exact {
                    lines.push(format!(
                        "{}[={number}] = {}",
                        entry.key,
                        as_written(template)
                    ));
                }
                for (category, template) in forms {
                    let form = format!("{category:?}").to_lowercase();
                    lines.push(format!("{}[{form}] = {}", entry.key, as_written(template)));
                }
            }
        }
    }
    lines
}

#[test]
fn english_reads_exactly_as_checked_in() {
    let golden: Vec<&str> = GOLDEN.lines().collect();
    let english = english_lines();
    for (index, line) in english.iter().enumerate() {
        assert_eq!(
            golden.get(index).copied(),
            Some(line.as_str()),
            "line {}: en.txt and english_golden.txt differ; update both together",
            index + 1
        );
    }
    assert_eq!(
        golden.len(),
        english.len(),
        "english_golden.txt has extra lines"
    );
}

#[test]
#[ignore = "prints the golden file when English changes on purpose"]
fn print_english_golden() {
    for line in english_lines() {
        println!("{line}");
    }
}
