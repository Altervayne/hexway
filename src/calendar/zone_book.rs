//! The zones one file's events are read in, resolved once per id: the
//! provider first, with the id as written and then without a vendor's
//! prefix, then the file's own `VTIMEZONE`. The provider wins over the file
//! because exporters copy a zone's rules as they were when the event was
//! made, and a stale block (Mexico's summer time, dropped in 2022) would move
//! a meeting an hour; Windows' data is kept current. An id neither knows is
//! read in the local zone and flagged, never placed at a guessed hour.

// -- Std Imports --
use std::collections::HashMap;
use std::rc::Rc;

// -- Crate Imports --
use super::budget::Budget;
use super::civil::SECONDS_PER_DAY;
use super::file_zone::FileZone;
use super::ics::{DateValue, ZoneRecord};
use super::reader_time::{instant_of_wall, zone_id_candidates};
use super::zone::{FixedOffset, ZoneProvider, ZoneRules};

/// The zones a file's events need.
pub struct ZoneBook<'a> {
    provider: &'a dyn ZoneProvider,
    pub local: Rc<dyn ZoneRules>,
    utc: Rc<dyn ZoneRules>,
    file_zones: &'a [ZoneRecord],
    /// Each id met so far and what it resolved to.
    resolved: HashMap<String, Option<Rc<dyn ZoneRules>>>,
}

impl<'a> ZoneBook<'a> {
    pub fn new(provider: &'a dyn ZoneProvider, file_zones: &'a [ZoneRecord]) -> ZoneBook<'a> {
        ZoneBook {
            provider,
            local: Rc::from(provider.local()),
            utc: Rc::new(FixedOffset(0)),
            file_zones,
            resolved: HashMap::new(),
        }
    }

    /// The zone `id` names, or `None` when nothing knows it.
    fn zone(&mut self, id: &str, budget: &mut Budget<'_>) -> Option<Rc<dyn ZoneRules>> {
        if let Some(known) = self.resolved.get(id) {
            return known.clone();
        }
        let from_provider = zone_id_candidates(id)
            .into_iter()
            .find_map(|candidate| self.provider.resolve(candidate))
            .map(Rc::from);
        let found = from_provider.or_else(|| {
            let record = self.file_zones.iter().find(|record| record.id == id)?;
            let zone: Rc<dyn ZoneRules> = Rc::new(FileZone::build(record, budget)?);
            Some(zone)
        });
        self.resolved.insert(id.to_owned(), found.clone());
        found
    }

    /// The zone `value` is read in, and whether its zone was unknown and the
    /// local one stands in.
    pub fn rules_for(&mut self, value: &DateValue, budget: &mut Budget<'_>) -> (Rc<dyn ZoneRules>, bool) {
        match value {
            DateValue::Utc(_) => (Rc::clone(&self.utc), false),
            DateValue::Zoned { zone, .. } => match self.zone(zone, budget) {
                Some(rules) => (rules, false),
                None => (Rc::clone(&self.local), true),
            },
            DateValue::Date(_) | DateValue::Floating(_) => (Rc::clone(&self.local), false),
        }
    }

    /// The instant `value` names; a date names its local midnight.
    pub fn instant(&mut self, value: &DateValue, budget: &mut Budget<'_>) -> i64 {
        let (rules, _) = self.rules_for(value, budget);
        instant_of_wall(rules.as_ref(), wall_of(value))
    }
}

/// The wall time `value` is written as: a date at its midnight, UTC as its
/// own instant.
pub fn wall_of(value: &DateValue) -> i64 {
    match value {
        DateValue::Date(date) => date.day_number() * SECONDS_PER_DAY,
        DateValue::Utc(instant) => *instant,
        DateValue::Zoned { wall, .. } | DateValue::Floating(wall) => *wall,
    }
}
