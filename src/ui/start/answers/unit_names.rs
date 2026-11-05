//! The names units are typed as. Each unit's catalog line lists them in the
//! active language and English gives its own too; they are compared folded
//! (case and accents aside), except the abbreviations marked `=`, whose case
//! carries meaning (a byte is B, a bit b), which match only as written. A name
//! two units of one kind share (a gallon, a pint, a ton) gives no answer; a
//! name units of different kinds share is settled by the other side of the
//! query: the kinds both sides name, the one holding a unit Start has always
//! known first, then the first in the table's order.

// -- Std Imports --
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

// -- Crate Imports --
use super::unit_table::{LEGACY, units};
use crate::locale::{Catalog, folded_text};

/// Every unit name of one language and of English, with the units it names:
/// those compared folded, and those compared as written.
pub(super) struct Names {
    folded: HashMap<String, Vec<usize>>,
    exact: HashMap<String, Vec<usize>>,
}

/// How a pair of typed names resolves.
pub(super) enum Resolved {
    /// The units, as indices into the table.
    Pair(usize, usize),
    /// A side names nothing.
    Unknown,
    /// Both name something, but the names do not settle on one unit of one kind.
    Declined,
}

/// The names of `catalog`'s language and of English, built once per language.
pub(super) fn index(catalog: &Catalog) -> &'static Names {
    static CACHE: Mutex<Vec<(String, &'static Names)>> = Mutex::new(Vec::new());
    let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, names)) = cache.iter().find(|(tag, _)| tag == catalog.tag()) {
        return names;
    }
    let names: &'static Names = Box::leak(Box::new(build(catalog)));
    cache.push((catalog.tag().to_owned(), names));
    names
}

fn build(catalog: &Catalog) -> Names {
    let mut names = Names {
        folded: HashMap::new(),
        exact: HashMap::new(),
    };
    for language in [catalog, Catalog::english()] {
        for (unit, line) in units().iter().map(|unit| unit.line()).enumerate() {
            let Some((_, typed)) = language.text(line).split_once('|') else {
                continue;
            };
            for written in typed.split(',') {
                let (text, map) = match written.trim().strip_prefix('=') {
                    Some(exact) => (spaced(exact), &mut names.exact),
                    None => (normalized(written), &mut names.folded),
                };
                if text.is_empty() {
                    continue;
                }
                let held = map.entry(text).or_default();
                if !held.contains(&unit) {
                    held.push(unit);
                }
            }
        }
    }
    names
}

impl Names {
    /// The units `typed` names: as written for an exact name, folded for any
    /// other.
    fn named(&self, typed: &str) -> Vec<usize> {
        let mut units: Vec<usize> = Vec::new();
        for held in [self.exact.get(&spaced(typed)), self.folded.get(&normalized(typed))] {
            units.extend(held.into_iter().flatten());
        }
        units.sort_unstable();
        units.dedup();
        units
    }

    /// The one unit `typed` names alone: the only one it names, or of several
    /// kinds' the one Start has always known when it is the only such. A name
    /// two units of one kind share names no unit.
    pub(super) fn sole(&self, typed: &str) -> Option<usize> {
        let named = self.named(typed);
        if let [only] = named[..] {
            return Some(only);
        }
        let table = units();
        let mut known = named.iter().copied().filter(|&unit| table[unit].has(LEGACY));
        let first = known.next()?;
        let alone = known.next().is_none()
            && named.iter().all(|&unit| unit == first || table[unit].category() != table[first].category());
        alone.then_some(first)
    }

    /// The units `from` and `to` name, when they settle on one unit each of
    /// one kind.
    pub(super) fn resolve(&self, from: &str, to: &str) -> Resolved {
        let (from, to) = (self.named(from), self.named(to));
        if from.is_empty() || to.is_empty() {
            return Resolved::Unknown;
        }
        let table = units();
        let kind = |unit: usize| table[unit].category();
        let known = |kind_named| {
            from.iter()
                .chain(&to)
                .any(|&unit| kind(unit) == kind_named && table[unit].has(LEGACY))
        };
        let chosen = from
            .iter()
            .map(|&unit| kind(unit))
            .filter(|&named| to.iter().any(|&unit| kind(unit) == named))
            .min_by_key(|&named| (!known(named), named));
        let Some(chosen) = chosen else {
            return Resolved::Declined;
        };
        let one = |units: &[usize]| {
            let mut inside = units.iter().copied().filter(|&unit| kind(unit) == chosen);
            match (inside.next(), inside.next()) {
                (Some(unit), None) => Some(unit),
                _ => None,
            }
        };
        match (one(&from), one(&to)) {
            (Some(from), Some(to)) => Resolved::Pair(from, to),
            _ => Resolved::Declined,
        }
    }
}

/// `text` with the squared and cubed signs as digits, a degree sign joined
/// to its letter, and spaces single; case and accents kept.
pub(super) fn spaced(text: &str) -> String {
    let joined = text
        .replace('\u{b2}', "2")
        .replace('\u{b3}', "3")
        .replace('\u{a0}', " ")
        .replace("\u{b0} ", "\u{b0}");
    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `text` as most names are compared: spaced, then case and accents folded.
pub(super) fn normalized(text: &str) -> String {
    spaced(&folded_text(&spaced(text)))
}
