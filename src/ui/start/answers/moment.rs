//! What date and time answers read besides the query: the zones Windows
//! knows, the person's regional format, and the moment the query is asked.
//! The application hands the zones and the format over at each open of
//! Start; the moment is read as the query is, so a Start left open still
//! answers with the time now.

// -- Std Imports --
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use crate::calendar::{CivilDate, RegionalFormat, WallTime, ZoneProvider, wall_of_instant};
use crate::locale::{Catalog, folded_text};

/// The zones and regional format date and time answers use.
#[derive(Clone)]
pub struct AnswerSources {
    pub zones: Rc<dyn ZoneProvider>,
    pub region: RegionalFormat,
}

/// The sources at one moment.
#[derive(Clone, Copy)]
pub(in crate::ui::start) struct Moment<'a> {
    /// In seconds since 1970 UTC.
    pub(in crate::ui::start) now: i64,
    pub(in crate::ui::start) sources: &'a AnswerSources,
}

impl<'a> Moment<'a> {
    /// `sources` as the system clock reads now.
    pub(in crate::ui::start) fn now(sources: &'a AnswerSources) -> Moment<'a> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs() as i64);
        Moment { now, sources }
    }

    /// The local wall time now.
    pub(super) fn local_wall(&self) -> Option<WallTime> {
        let local = self.sources.zones.local();
        WallTime::from_wall_seconds(wall_of_instant(local.as_ref(), self.now))
    }

    pub(super) fn today(&self) -> Option<CivilDate> {
        self.local_wall().map(|wall| wall.date)
    }
}

/// The phrases a comma list in the catalog and in English give, folded,
/// longest first so "what week" is tried before "week".
pub(super) fn phrases(catalog: &Catalog, key: crate::locale::TextKey) -> Vec<String> {
    let mut phrases: Vec<String> = [catalog.text(key), Catalog::english().text(key)]
        .iter()
        .flat_map(|list| list.split(','))
        .map(|phrase| folded_text(phrase.trim()))
        .filter(|phrase| !phrase.is_empty())
        .collect();
    phrases.sort_by_key(|phrase| std::cmp::Reverse(phrase.len()));
    phrases.dedup();
    phrases
}

/// What follows the first of `phrases` that opens `folded`, as a word of its
/// own.
pub(super) fn after_phrase<'q>(folded: &'q str, phrases: &[String]) -> Option<&'q str> {
    phrases.iter().find_map(|phrase| {
        let rest = folded.strip_prefix(phrase.as_str())?;
        let rest = rest.strip_prefix(' ')?;
        (!rest.trim().is_empty()).then(|| rest.trim())
    })
}

/// A provider for tests elsewhere in the ui: the local zone is UTC and no
/// other zone is known.
#[cfg(test)]
struct UtcOnly;

#[cfg(test)]
impl ZoneProvider for UtcOnly {
    fn resolve(&self, _id: &str) -> Option<Box<dyn crate::calendar::ZoneRules>> {
        None
    }

    fn local(&self) -> Box<dyn crate::calendar::ZoneRules> {
        Box::new(crate::calendar::FixedOffset(0))
    }
}

/// Sources for tests elsewhere in the ui: UTC, ISO weeks, day-first dates.
#[cfg(test)]
pub(in crate::ui) fn utc_sources() -> AnswerSources {
    AnswerSources {
        zones: Rc::new(UtcOnly),
        region: RegionalFormat::FALLBACK,
    }
}
