//! A catalog file read line by line on the shipped INI line model: whole-line
//! comments, `[section]` headers, `key = value` entries split on the first
//! `=`. Unlike the settings reader, a bad line costs only its own key, never
//! its section, so one typo cannot turn a surface's translation into English.
//! The comment lines directly above an entry are its note.

// -- Crate Imports --
use super::plural_rule::Category;
use crate::config::{LineKind, classify_line, split_text_lines};

/// The section that holds the catalog's header.
pub(super) const HEADER_SECTION: &str = "catalog";

/// Which form of its key an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Form {
    Bare,
    Category(Category),
    Exact(u64),
}

/// One entry as written.
#[derive(Clone, Debug)]
pub(super) struct RawEntry {
    /// The section, a dot, and the entry's key without its form.
    pub key: String,
    pub form: Form,
    pub value: &'static str,
    pub line: usize,
}

/// A whole file as written: its header lines and its entries.
#[derive(Default, Debug)]
pub(super) struct RawCatalog {
    pub header: Vec<(&'static str, &'static str)>,
    pub entries: Vec<RawEntry>,
}

/// One line the reader skipped, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub line: usize,
    pub reason: &'static str,
}

/// Read `source` line by line. Every faulty line is skipped and named.
pub(super) fn read_catalog(source: &'static str) -> (RawCatalog, Vec<Fault>) {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut raw = RawCatalog::default();
    let mut faults = Vec::new();
    let mut section: Option<&'static str> = None;
    for (index, line) in split_text_lines(source).into_iter().enumerate() {
        let line_number = index + 1;
        let mut fault = |reason| {
            faults.push(Fault {
                line: line_number,
                reason,
            })
        };
        match classify_line(line) {
            LineKind::Blank | LineKind::Comment => {}
            LineKind::Header(Ok(name)) if is_dotted_key(name) => {
                section = Some(name);
            }
            LineKind::Header(_) => {
                section = None;
                fault("a section header that does not read");
            }
            LineKind::Entry(Err(_)) => fault("a line with no key or no '='"),
            LineKind::Entry(Ok((key, value))) => {
                let Some(section) = section else {
                    fault("an entry outside any section");
                    continue;
                };
                if section == HEADER_SECTION {
                    if raw.header.iter().any(|(name, _)| *name == key) {
                        fault("a repeated header key");
                    } else {
                        raw.header.push((key, value));
                    }
                    continue;
                }
                let Some((name, form, value)) = entry_parts(key, value) else {
                    fault("a key that does not read");
                    continue;
                };
                let full = format!("{section}.{name}");
                if full.starts_with(HEADER_SECTION) && full[HEADER_SECTION.len()..].starts_with('.')
                {
                    fault("a key under the reserved catalog prefix");
                    continue;
                }
                if raw
                    .entries
                    .iter()
                    .any(|entry| entry.key == full && entry.form == form)
                {
                    fault("a repeated key");
                    continue;
                }
                raw.entries.push(RawEntry {
                    key: full,
                    form,
                    value,
                    line: line_number,
                });
            }
        }
    }
    (raw, faults)
}

/// The note on the entry at `line` (counted from 1): the comment lines
/// directly above it.
#[cfg(test)]
pub(super) fn note_above(source: &'static str, line: usize) -> Vec<&'static str> {
    let lines = split_text_lines(source.strip_prefix('\u{feff}').unwrap_or(source));
    let above = &lines[..line.saturating_sub(1).min(lines.len())];
    let mut note: Vec<&'static str> = above
        .iter()
        .rev()
        .take_while(|text| matches!(classify_line(text), LineKind::Comment))
        .map(|text| text.trim())
        .collect();
    note.reverse();
    note
}

/// An entry's key, form and value. The line splits on its first `=`, which
/// for an exact form `name[=N] = value` falls inside the brackets, so the
/// split is undone there.
fn entry_parts(
    key: &'static str,
    value: &'static str,
) -> Option<(&'static str, Form, &'static str)> {
    let Some(name) = key.strip_suffix('[') else {
        let (name, form) = split_form(key)?;
        return Some((name, form, value));
    };
    let close = value.find(']')?;
    let number = &value[..close];
    let value = value[close + 1..].trim_start().strip_prefix('=')?.trim();
    if !is_dotted_key(name)
        || number.is_empty()
        || !number.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    Some((name, Form::Exact(number.parse().ok()?), value))
}

/// An entry key and its form: `name` or `name[category]`.
fn split_form(key: &str) -> Option<(&str, Form)> {
    let Some(open) = key.find('[') else {
        return is_dotted_key(key).then_some((key, Form::Bare));
    };
    let name = &key[..open];
    let inner = key[open + 1..].strip_suffix(']')?;
    if !is_dotted_key(name) {
        return None;
    }
    Some((name, Form::Category(Category::parse(inner)?)))
}

/// Segments of `[a-z0-9_]+` joined by dots.
pub(super) fn is_dotted_key(key: &str) -> bool {
    !key.is_empty()
        && key.split('.').all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Form, note_above, read_catalog};
    use crate::locale::plural_rule::Category;

    #[test]
    fn a_bad_line_costs_only_itself_and_notes_attach_to_the_entry_below() {
        let source = "[catalog]\nlanguage = xx\n\n[menu]\n# Row note.\nclose = Close\nbroken line\nopen = Open\n[Bad Name]\nlost = x\n";
        let (raw, faults) = read_catalog(source);
        assert_eq!(raw.header, vec![("language", "xx")]);
        let keys: Vec<&str> = raw.entries.iter().map(|entry| entry.key.as_str()).collect();
        assert_eq!(keys, ["menu.close", "menu.open"]);
        assert_eq!(note_above(source, raw.entries[0].line), ["# Row note."]);
        assert!(note_above(source, raw.entries[1].line).is_empty());
        let lines: Vec<usize> = faults.iter().map(|fault| fault.line).collect();
        assert_eq!(lines, [7, 9, 10]);
    }

    #[test]
    fn forms_read_as_categories_or_exact_numbers() {
        let source = "[a]\nb[one] = x\nb[other] = y\nb[=0] = z = 0\nb[=x] = bad\nb[lots] = bad\nb[one] = again\n";
        let (raw, faults) = read_catalog(source);
        let forms: Vec<Form> = raw.entries.iter().map(|entry| entry.form).collect();
        assert_eq!(
            forms,
            [
                Form::Category(Category::One),
                Form::Category(Category::Other),
                Form::Exact(0)
            ]
        );
        assert_eq!(raw.entries[2].value, "z = 0");
        assert_eq!(faults.len(), 3);
    }

    #[test]
    fn line_endings_and_a_byte_order_mark_read_like_the_settings_files() {
        let (raw, faults) = read_catalog("\u{feff}[a]\r\nb = 1\rc = 2\nd = 3");
        assert!(faults.is_empty());
        assert_eq!(raw.entries.len(), 3);
    }
}
