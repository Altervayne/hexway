//! The places time answers and world clocks know: each named in every
//! language by its catalog line, "Shown name | typed names", with its zone.
//! A zone with no place of its own is shown by the last part of its id. A
//! world clock's name that is a place's own name, in English or in the
//! language shown, shows in the language shown; any other is shown as
//! written.

// -- Crate Imports --
use crate::locale::{Catalog, TemplateKey, TextKey, folded_text};

/// A place's offset from the local zone, as "+7 h".
const OFFSET: TemplateKey<1> = TemplateKey::new("calendar.world_offset", ["hours"]);

/// Each place's catalog entry, "Shown | typed names", and its zone.
pub const PLACES: [(TextKey, &str); 36] = [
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

/// A place's shown name in `catalog`'s language.
pub fn place_name(key: TextKey, catalog: &Catalog) -> String {
    let entry = catalog.text(key);
    entry.split_once('|').map_or(entry, |(shown, _)| shown).trim().to_owned()
}

/// The name a world clock on `zone` shows: the first place on that zone,
/// else the zone id's last part with its underscores as spaces.
pub fn zone_name(zone: &str, catalog: &Catalog) -> String {
    let place = PLACES
        .iter()
        .find(|(_, place_zone)| place_zone.eq_ignore_ascii_case(zone.trim()));
    match place {
        Some((key, _)) => place_name(*key, catalog),
        None => zone.trim().rsplit('/').next().unwrap_or(zone).replace('_', " "),
    }
}

/// The name a world clock on `zone` shows: its `label` when it has one, in
/// `catalog`'s language when the label is a place's own name in English or
/// in that language, else as written; without one, the zone's own name.
pub fn world_clock_name(label: Option<&str>, zone: &str, catalog: &Catalog) -> String {
    let Some(label) = label.map(str::trim).filter(|label| !label.is_empty()) else {
        return zone_name(zone, catalog);
    };
    let folded = folded_text(label);
    let place = PLACES.iter().find(|(key, _)| {
        [catalog, Catalog::english()]
            .iter()
            .any(|language| folded_text(&place_name(*key, language)) == folded)
    });
    place.map_or_else(|| label.to_owned(), |(key, _)| place_name(*key, catalog))
}

/// An offset from the local zone, in seconds, as a person reads it: "+7 h",
/// "-3:30 h".
pub fn offset_hours(seconds: i32, catalog: &Catalog) -> String {
    let sign = if seconds < 0 { '-' } else { '+' };
    let magnitude = seconds.unsigned_abs();
    let (hours, minutes) = (magnitude / 3600, magnitude / 60 % 60);
    let hours = if minutes == 0 {
        format!("{sign}{hours}")
    } else {
        format!("{sign}{hours}:{minutes:02}")
    };
    catalog.fill(OFFSET, [&hours])
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PLACES, offset_hours, zone_name};
    use crate::locale::Catalog;

    #[test]
    fn a_zone_shows_by_its_first_place_or_by_its_last_part() {
        let english = Catalog::english();
        assert_eq!(zone_name("Asia/Tokyo", english), "Tokyo");
        assert_eq!(zone_name("america/toronto", english), "Toronto");
        assert_eq!(zone_name("America/Argentina/Buenos_Aires", english), "Buenos Aires");
        assert!(PLACES.iter().all(|(key, _)| !super::place_name(*key, english).is_empty()));
    }

    #[test]
    fn offsets_read_in_whole_hours_or_with_their_minutes() {
        let english = Catalog::english();
        assert_eq!(offset_hours(7 * 3600, english), "+7 h");
        assert_eq!(offset_hours(-6 * 3600, english), "-6 h");
        assert_eq!(offset_hours(3 * 3600 + 1800, english), "+3:30 h");
        assert_eq!(offset_hours(0, english), "+0 h");
    }

    #[test]
    fn a_world_clock_named_as_a_place_shows_in_the_language_shown() {
        use super::{TextKey, place_name, world_clock_name};
        let french = Catalog::bundled("fr").expect("bundled");
        let shown = world_clock_name(Some("Montreal"), "America/Toronto", french);
        assert_eq!(shown, place_name(TextKey::new("place.montreal"), french));
        assert_ne!(shown, "Montreal", "a label written in English follows the language");
        assert_eq!(world_clock_name(Some("HQ"), "America/Toronto", french), "HQ", "a label of one's own stays");
        assert_eq!(world_clock_name(Some("London"), "Europe/London", french), "Londres");
        assert_eq!(world_clock_name(None, "Asia/Tokyo", Catalog::english()), "Tokyo");
        assert_eq!(world_clock_name(Some(" "), "Asia/Tokyo", Catalog::english()), "Tokyo");
    }
}
