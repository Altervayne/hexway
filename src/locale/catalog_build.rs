//! A read catalog assembled into its lookup table. English is the reference:
//! every key it defines exists in every catalog. Another catalog is merged
//! over its fallback at load, key by key, and a key that is missing, empty,
//! or shaped unlike the fallback's takes the fallback's whole entry, so a
//! shown sentence is never half one language and lookups never fall back at
//! run time. Every reason a line or key was not used is kept for the tests.

// -- Crate Imports --
use super::catalog::{Catalog, Entry, Grouping, Spacing, Value};
use super::catalog_read::{Form, RawCatalog, RawEntry, read_catalog};
use super::plural_rule::PluralRule;
use super::template::Template;

/// The placeholder a count key's number fills.
pub(super) const COUNT: &str = "count";

/// What was not used of a catalog: lines and keys that do not read on their
/// own, and keys that do not match English.
#[derive(Default, Debug)]
pub(super) struct CatalogProblems {
    pub reading: Vec<String>,
    pub merging: Vec<String>,
}

/// Build a catalog from its text, over `fallback` when it is not English.
/// The problems name a line or a key; a catalog whose header does not read
/// is `None`.
pub(super) fn build_catalog(
    source: &'static str,
    fallback: Option<&Catalog>,
) -> (Option<Catalog>, CatalogProblems) {
    let (raw, faults) = read_catalog(source);
    let mut problems = CatalogProblems {
        reading: faults
            .iter()
            .map(|fault| format!("line {}: {}", fault.line, fault.reason))
            .collect(),
        merging: Vec::new(),
    };
    let Some(mut catalog) = read_header(&raw, &mut problems.reading) else {
        return (None, problems);
    };
    let mut own = assemble_entries(&raw, catalog.plural, &mut problems.reading);
    if catalog.spacing == Spacing::French {
        for entry in &mut own {
            entry.value = entry.value.map(Template::with_french_spacing);
        }
    }
    catalog.entries = match fallback {
        None => own,
        Some(fallback) => merge(own, fallback, &mut problems.merging),
    };
    (Some(catalog), problems)
}

fn read_header(raw: &RawCatalog, problems: &mut Vec<String>) -> Option<Catalog> {
    let field = |name: &str| {
        raw.header
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
    };
    let mut missing = |name: &str| {
        problems.push(format!("header: no usable {name}"));
    };
    let language = field("language").filter(|tag| super::language::is_language_tag(tag));
    let name = field("name").filter(|name| !name.is_empty());
    let plural = field("plural").and_then(PluralRule::parse);
    let decimal = match field("decimal") {
        Some(".") => Some('.'),
        Some(",") => Some(','),
        _ => None,
    };
    let group = match field("group").unwrap_or("none") {
        "none" => Some(Grouping::None),
        "comma" => Some(Grouping::Comma),
        "space" => Some(Grouping::Space),
        _ => None,
    };
    let spacing = match field("spacing").unwrap_or("plain") {
        "plain" => Some(Spacing::Plain),
        "french" => Some(Spacing::French),
        _ => None,
    };
    for (present, key) in [
        (language.is_some(), "language"),
        (name.is_some(), "name"),
        (plural.is_some(), "plural"),
        (decimal.is_some(), "decimal"),
        (group.is_some(), "group"),
        (spacing.is_some(), "spacing"),
    ] {
        if !present {
            missing(key);
        }
    }
    for (key, _) in &raw.header {
        if !matches!(
            *key,
            "language" | "name" | "plural" | "decimal" | "group" | "spacing" | "fallback"
        ) {
            problems.push(format!("header: unknown key {key}"));
        }
    }
    Some(Catalog {
        language: language?.to_ascii_lowercase(),
        name: name?.to_owned(),
        plural: plural?,
        decimal: decimal?,
        group: group?,
        spacing: spacing?,
        fallback: field("fallback").map(str::to_owned),
        entries: Vec::new(),
    })
}

/// Group the entries by key into values, dropping each key that does not
/// read as a whole.
fn assemble_entries(raw: &RawCatalog, rule: PluralRule, problems: &mut Vec<String>) -> Vec<Entry> {
    let mut keys: Vec<&str> = raw.entries.iter().map(|entry| entry.key.as_str()).collect();
    keys.sort_unstable();
    keys.dedup();
    let mut entries = Vec::new();
    for key in keys {
        let lines: Vec<&RawEntry> = raw
            .entries
            .iter()
            .filter(|entry| entry.key == key)
            .collect();
        match assemble_value(&lines, rule) {
            Ok(value) => entries.push(Entry {
                key: key.to_owned(),
                value,
            }),
            Err(reason) => problems.push(format!("line {}: {key}: {reason}", lines[0].line)),
        }
    }
    entries
}

fn assemble_value(lines: &[&RawEntry], rule: PluralRule) -> Result<Value, String> {
    let mut templates = Vec::new();
    for line in lines {
        if line.value.is_empty() {
            return Err("an empty value".to_owned());
        }
        let template = Template::parse(line.value).map_err(|fault| format!("braces: {fault:?}"))?;
        templates.push((line.form, template));
    }
    if let [(Form::Bare, template)] = templates.as_slice() {
        if template.placeholders().contains(&COUNT) {
            return Err("{count} on a key with no count forms".to_owned());
        }
        return Ok(Value::Single(template.clone()));
    }
    if templates.iter().any(|(form, _)| *form == Form::Bare) {
        return Err("both a bare value and count forms".to_owned());
    }
    let mut forms = Vec::new();
    let mut exact = Vec::new();
    for (form, template) in templates {
        match form {
            Form::Category(category) if !rule.categories().contains(&category) => {
                return Err(format!("a {category:?} form the rule never gives"));
            }
            Form::Category(category) => {
                if !template.placeholders().contains(&COUNT) && !rule.is_single_number(category) {
                    return Err(format!(
                        "a {category:?} form without {{count}} that shows several numbers"
                    ));
                }
                forms.push((category, template));
            }
            Form::Exact(number) => exact.push((number, template)),
            Form::Bare => {}
        }
    }
    for category in rule.categories() {
        if !forms.iter().any(|(form, _)| form == category) {
            return Err(format!("no {category:?} form"));
        }
    }
    let shapes: Vec<Vec<&str>> = forms
        .iter()
        .map(|(_, template)| template)
        .chain(exact.iter().map(|(_, template)| template))
        .map(|template| without_count(template.placeholders()))
        .collect();
    if shapes.windows(2).any(|pair| pair[0] != pair[1]) {
        return Err("forms with different placeholders".to_owned());
    }
    Ok(Value::Counted { forms, exact, rule })
}

/// The sections that copy Windows' own words, which a catalog holds only once
/// they are copied from that language's Windows.
const COPIED_FROM_WINDOWS: [&str; 1] = ["winx."];

/// Whether `key` is one of Windows' own words, which a catalog may lack.
pub(super) fn copied_from_windows(key: &str) -> bool {
    COPIED_FROM_WINDOWS.iter().any(|section| key.starts_with(section))
}

/// Every English key, each the catalog's own when it reads and has English's
/// shape, else English's whole entry; a missing key of Windows' own words
/// takes English's quietly.
fn merge(own: Vec<Entry>, fallback: &Catalog, problems: &mut Vec<String>) -> Vec<Entry> {
    for entry in &own {
        if fallback.entry(&entry.key).is_none() {
            problems.push(format!("{}: a key English does not have", entry.key));
        }
    }
    fallback
        .entries
        .iter()
        .map(|reference| {
            let mine = own.iter().find(|entry| entry.key == reference.key);
            let value = match mine {
                Some(entry) if same_shape(&entry.value, &reference.value) => entry.value.clone(),
                Some(_) => {
                    problems.push(format!(
                        "{}: placeholders or forms unlike English",
                        reference.key
                    ));
                    reference.value.clone()
                }
                // Windows' own words wait to be copied from that language's
                // Windows, never translated: English shows until then.
                None if copied_from_windows(&reference.key) => reference.value.clone(),
                None => {
                    problems.push(format!("{}: missing", reference.key));
                    reference.value.clone()
                }
            };
            Entry {
                key: reference.key.clone(),
                value,
            }
        })
        .collect()
}

/// Whether two values are the same kind with the same placeholders.
fn same_shape(value: &Value, reference: &Value) -> bool {
    match (value, reference) {
        (Value::Single(own), Value::Single(english)) => {
            own.placeholders() == english.placeholders()
        }
        (Value::Counted { .. }, Value::Counted { .. }) => {
            value.placeholders_without_count() == reference.placeholders_without_count()
        }
        _ => false,
    }
}

pub(super) fn without_count(mut names: Vec<&'static str>) -> Vec<&'static str> {
    names.retain(|name| *name != COUNT);
    names
}

impl Value {
    /// The value's placeholders other than `{count}`, from its first form.
    pub(super) fn placeholders_without_count(&self) -> Vec<&'static str> {
        match self {
            Value::Single(template) => template.placeholders(),
            Value::Counted { forms, .. } => forms
                .first()
                .map(|(_, template)| without_count(template.placeholders()))
                .unwrap_or_default(),
        }
    }

    pub(super) fn map(&self, change: impl Fn(&Template) -> Template) -> Value {
        match self {
            Value::Single(template) => Value::Single(change(template)),
            Value::Counted { forms, exact, rule } => Value::Counted {
                rule: *rule,
                forms: forms
                    .iter()
                    .map(|(category, template)| (*category, change(template)))
                    .collect(),
                exact: exact
                    .iter()
                    .map(|(number, template)| (*number, change(template)))
                    .collect(),
            },
        }
    }
}
