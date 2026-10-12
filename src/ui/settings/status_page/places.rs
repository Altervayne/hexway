//! The field that adds a world clock: a city as the places' catalog names it
//! in either language (the names time answers know, accents and case
//! ignored), or a time zone written as IANA writes it. A city that shares its
//! zone with another keeps its own name beside the zone, written in English
//! and shown in the language shown, so Montreal does not show as Toronto. Anything else is refused under the
//! field, and the clock's zone is checked against Windows' own data where it
//! shows.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::super::outcome::SettingsOutcome;
use super::super::rows::RowId;
use crate::config::Edit;
use crate::locale::{Catalog, folded_text};
use crate::ui::copy::{PLACES, Phrase, place_name, world_clock_name, zone_name};

/// The longest zone id taken.
const ZONE_CAP: usize = 64;

/// The place `text` names: the zone, and the name to keep beside it when
/// the zone's own name would be another city's.
fn place_for(text: &str, catalog: &Catalog) -> Option<(String, Option<String>)> {
    let folded = folded_text(text.trim());
    let named = PLACES.iter().find(|(key, _)| {
        [catalog, Catalog::english()].iter().any(|language| {
            let entry = language.text(*key);
            let (shown, typed) = entry.split_once('|').unwrap_or((entry, ""));
            std::iter::once(shown)
                .chain(typed.split(','))
                .any(|name| !name.trim().is_empty() && folded_text(name.trim()) == folded)
        })
    });
    if let Some((key, zone)) = named {
        let english = Catalog::english();
        let name = place_name(*key, english);
        let label = (zone_name(zone, english) != name).then_some(name);
        return Some(((*zone).to_owned(), label));
    }
    let zone = text.trim();
    let looks_like_zone = zone.len() <= ZONE_CAP
        && zone.contains('/')
        && zone.split('/').all(|part| part.chars().next().is_some_and(|first| first.is_ascii_alphabetic()))
        && zone.chars().all(|character| character.is_ascii_alphanumeric() || "/_-+".contains(character));
    looks_like_zone.then(|| (zone.to_owned(), None))
}

impl SettingsView {
    /// Add the world clock the place field names, as one step, or say why
    /// not.
    pub(in crate::ui) fn apply_place_field(&mut self, text: &str) -> Option<SettingsOutcome> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let Some(slot) = self.free_world_slot() else {
            self.note = Some((RowId::WorldPlace, Phrase::new(copy::WORLD_FULL)));
            return Some(SettingsOutcome::redraw(true));
        };
        let Some((zone, label)) = place_for(text, self.catalog) else {
            self.note = Some((RowId::WorldPlace, Phrase::new(copy::WORLD_NOT_A_PLACE)));
            return Some(SettingsOutcome::redraw(true));
        };
        let shown = world_clock_name(label.as_deref(), &zone, self.catalog);
        let slot = slot as u8;
        let edits = vec![
            Edit::WorldZone { slot, zone },
            Edit::WorldLabel {
                slot,
                label: label.unwrap_or_default(),
            },
        ];
        let step = Phrase::new(copy::STEP_WORLD_ADDED).with("place", shown);
        Some(self.commit_edits((edits, step), None))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::place_for;
    use crate::locale::Catalog;

    #[test]
    fn a_city_in_either_language_or_a_zone_id_names_a_place() {
        let english = Catalog::english();
        assert_eq!(place_for("tokyo", english), Some(("Asia/Tokyo".to_owned(), None)));
        let french = Catalog::bundled("fr").expect("bundled");
        assert_eq!(place_for("Tokyo", french).map(|(zone, _)| zone), Some("Asia/Tokyo".to_owned()));
        let typed_in_french = place_for("montreal", french).and_then(|(_, label)| label);
        assert_eq!(typed_in_french.as_deref(), Some("Montreal"), "kept as the place, not the language");
        let (zone, label) = place_for("Montreal", english).expect("a place");
        assert_eq!(zone, "America/Toronto");
        assert!(label.is_some(), "Montreal keeps its own name beside Toronto's zone");
        assert_eq!(place_for("Asia/Kathmandu", english), Some(("Asia/Kathmandu".to_owned(), None)));
        assert_eq!(place_for("America/Argentina/Buenos_Aires", english).map(|(zone, _)| zone), Some("America/Argentina/Buenos_Aires".to_owned()));
        assert_eq!(place_for("Asia//Tokyo", english), None);
        assert_eq!(place_for("Atlantis", english), None);
        assert_eq!(place_for("rm -rf /", english), None);
    }
}
