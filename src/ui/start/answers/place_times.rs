//! Time answers: "time in Tokyo" gives the time there now, with "tomorrow"
//! or "yesterday" when its day is not the local one, and its offset from
//! UTC. Places are a table of cities, each named in every language by the
//! catalog; an IANA id ("Europe/Paris") is understood as written. The zone
//! comes from Windows' own data, so a place's summer time is its own.

// -- Crate Imports --
use super::Answer;
use super::moment::{Moment, after_phrase, phrases};
use crate::calendar::{PlaceTime, ZoneRules};
use crate::locale::{Catalog, TemplateKey, TextKey, folded_text};

/// The words that ask the time in a place, as in "time in Tokyo".
const TIME_WORDS: TextKey = TextKey::new("answer.time_words");
const TIME_ECHO: TemplateKey<2> = TemplateKey::new("answer.time_echo", ["place", "offset"]);
const TIME_TOMORROW: TemplateKey<1> = TemplateKey::new("answer.time_tomorrow", ["time"]);
const TIME_YESTERDAY: TemplateKey<1> = TemplateKey::new("answer.time_yesterday", ["time"]);

/// Each place's catalog entry, "Shown | typed names", and its zone.
const PLACES: [(TextKey, &str); 36] = [
    (TextKey::new("place.london"), "Europe/London"),
    (TextKey::new("place.dublin"), "Europe/Dublin"),
    (TextKey::new("place.lisbon"), "Europe/Lisbon"),
    (TextKey::new("place.paris"), "Europe/Paris"),
    (TextKey::new("place.brussels"), "Europe/Brussels"),
    (TextKey::new("place.amsterdam"), "Europe/Amsterdam"),
    (TextKey::new("place.geneva"), "Europe/Zurich"),
    (TextKey::new("place.berlin"), "Europe/Berlin"),
    (TextKey::new("place.madrid"), "Europe/Madrid"),
    (TextKey::new("place.rome"), "Europe/Rome"),
    (TextKey::new("place.athens"), "Europe/Athens"),
    (TextKey::new("place.istanbul"), "Europe/Istanbul"),
    (TextKey::new("place.moscow"), "Europe/Moscow"),
    (TextKey::new("place.cairo"), "Africa/Cairo"),
    (TextKey::new("place.johannesburg"), "Africa/Johannesburg"),
    (TextKey::new("place.dubai"), "Asia/Dubai"),
    (TextKey::new("place.mumbai"), "Asia/Kolkata"),
    (TextKey::new("place.bangkok"), "Asia/Bangkok"),
    (TextKey::new("place.singapore"), "Asia/Singapore"),
    (TextKey::new("place.hong_kong"), "Asia/Hong_Kong"),
    (TextKey::new("place.beijing"), "Asia/Shanghai"),
    (TextKey::new("place.seoul"), "Asia/Seoul"),
    (TextKey::new("place.tokyo"), "Asia/Tokyo"),
    (TextKey::new("place.sydney"), "Australia/Sydney"),
    (TextKey::new("place.auckland"), "Pacific/Auckland"),
    (TextKey::new("place.honolulu"), "Pacific/Honolulu"),
    (TextKey::new("place.los_angeles"), "America/Los_Angeles"),
    (TextKey::new("place.denver"), "America/Denver"),
    (TextKey::new("place.chicago"), "America/Chicago"),
    (TextKey::new("place.mexico_city"), "America/Mexico_City"),
    (TextKey::new("place.new_york"), "America/New_York"),
    (TextKey::new("place.toronto"), "America/Toronto"),
    (TextKey::new("place.montreal"), "America/Toronto"),
    (TextKey::new("place.sao_paulo"), "America/Sao_Paulo"),
    (TextKey::new("place.reunion"), "Indian/Reunion"),
    (TextKey::new("place.noumea"), "Pacific/Noumea"),
];

/// The place `folded` names, by the catalog's names or English's: its shown
/// name and its zone.
fn named_place(folded: &str, catalog: &Catalog) -> Option<(String, &'static str)> {
    PLACES.iter().find_map(|(key, zone)| {
        let named = [catalog, Catalog::english()].iter().any(|language| {
            let entry = language.text(*key);
            let names = entry.split_once('|').map_or(entry, |(_, names)| names);
            names.split(',').any(|name| folded_text(name.trim()) == folded)
        });
        let entry = catalog.text(*key);
        let shown = entry.split_once('|').map_or(entry, |(shown, _)| shown).trim();
        named.then(|| (shown.to_owned(), *zone))
    })
}

/// An offset from UTC as a person reads it: "UTC+9", "UTC-3:30", "UTC".
fn offset_text(offset: i32) -> String {
    let (sign, magnitude) = if offset < 0 { ('-', -offset) } else { ('+', offset) };
    let (hours, minutes) = (magnitude / 3600, magnitude / 60 % 60);
    match (hours, minutes) {
        (0, 0) => "UTC".to_owned(),
        (_, 0) => format!("UTC{sign}{hours}"),
        _ => format!("UTC{sign}{hours}:{minutes:02}"),
    }
}

/// The answer to `query` if it asks the time in a place.
pub(super) fn time_answer(query: &str, catalog: &Catalog, moment: Moment<'_>) -> Option<Answer> {
    let folded = folded_text(query.trim());
    let rest = after_phrase(&folded, &phrases(catalog, TIME_WORDS))?;
    let zones = &moment.sources.zones;
    let (shown, rules): (String, Box<dyn ZoneRules>) = match named_place(rest, catalog) {
        Some((shown, zone)) => (shown, zones.resolve(zone)?),
        None => {
            let written = query.split_whitespace().last()?;
            (written.to_owned(), zones.resolve(written)?)
        }
    };
    let local = moment.sources.zones.local();
    let there = PlaceTime::at(rules.as_ref(), local.as_ref(), moment.now)?;
    let time = format!("{:02}:{:02}", there.wall.hour(), there.wall.minute());
    let value = match there.days_from_local {
        0 => time,
        days if days > 0 => catalog.fill(TIME_TOMORROW, [&time]),
        _ => catalog.fill(TIME_YESTERDAY, [&time]),
    };
    Some(Answer {
        echo: catalog.fill(TIME_ECHO, [&shown, &offset_text(there.offset)]),
        value,
        swatch: None,
    })
}
