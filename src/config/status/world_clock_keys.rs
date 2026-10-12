//! `[clock] world_zone_1` and `world_zone_2`: the places a world clock shows,
//! each by its zone as written (an IANA id such as `Asia/Tokyo`, or a
//! Windows one), and `world_label_1`, `world_label_2`, the name shown in place
//! of the zone's own, written only when two places share one zone. A zone is
//! checked against Windows' own data when it is shown, not here: config
//! knows no zones, and one Windows does not know shows no clock.

// -- Crate Imports --
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::IniSection;

/// How many world clocks can be set.
pub const WORLD_CLOCK_SLOTS: usize = 2;

const KEY_ZONES: [&str; WORLD_CLOCK_SLOTS] = ["world_zone_1", "world_zone_2"];
const KEY_LABELS: [&str; WORLD_CLOCK_SLOTS] = ["world_label_1", "world_label_2"];

/// The world clock keys, for the section's own list of keys.
pub(in crate::config) const WORLD_CLOCK_KEYS: [&str; WORLD_CLOCK_SLOTS * 2] =
    [KEY_ZONES[0], KEY_ZONES[1], KEY_LABELS[0], KEY_LABELS[1]];

/// The longest label kept; a longer one is cut to it.
const LABEL_CAP: usize = 24;
/// The longest zone id read.
const ZONE_CAP: usize = 64;

const EXPECTED_ZONE: &str = "a time zone such as Asia/Tokyo";

pub(in crate::config) fn world_zone_key(slot: usize) -> &'static str {
    KEY_ZONES[slot.min(WORLD_CLOCK_SLOTS - 1)]
}

pub(in crate::config) fn world_label_key(slot: usize) -> &'static str {
    KEY_LABELS[slot.min(WORLD_CLOCK_SLOTS - 1)]
}

/// What one file says about the world clocks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorldClockLayer {
    pub zones: [Option<String>; WORLD_CLOCK_SLOTS],
    pub labels: [Option<String>; WORLD_CLOCK_SLOTS],
}

/// A world clock as it resolves: its zone as written and the name shown in
/// place of the zone's own, if one is set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldClock {
    pub zone: String,
    pub label: Option<String>,
}

/// Whether `zone` reads as a zone id: letters, digits, `/`, `_`, `-`, `+`
/// and the spaces of a Windows id, starting with a letter.
fn is_zone_id(zone: &str) -> bool {
    zone.len() <= ZONE_CAP
        && zone.chars().next().is_some_and(|first| first.is_ascii_alphabetic())
        && zone
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "/_-+ ".contains(character))
}

/// Read the world clock keys of a `[clock]` section into `layer`.
pub(in crate::config) fn read_world_clocks(
    section: &IniSection,
    layer: &mut WorldClockLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for slot in 0..WORLD_CLOCK_SLOTS {
        if let Some(entry) = section.entry(KEY_ZONES[slot]) {
            let zone = entry.value.trim();
            if is_zone_id(zone) {
                layer.zones[slot] = Some(zone.to_owned());
            } else if !zone.is_empty() {
                diagnostics.push(Diagnostic::new(
                    entry.line_number,
                    DiagnosticKind::InvalidValue {
                        section: section.name.clone(),
                        key: entry.key.clone(),
                        value: entry.value.clone(),
                        expected: EXPECTED_ZONE,
                        used: "no clock".to_owned(),
                    },
                ));
            }
        }
        if let Some(entry) = section.entry(KEY_LABELS[slot]) {
            let label: String = entry
                .value
                .trim()
                .chars()
                .filter(|character| !character.is_control())
                .take(LABEL_CAP)
                .collect();
            layer.labels[slot] = (!label.is_empty()).then_some(label);
        }
    }
}

impl WorldClockLayer {
    /// The clocks `config` and `settings` set together: a slot's zone and
    /// label come from the first file that sets its zone.
    pub fn layered(config: &WorldClockLayer, settings: &WorldClockLayer) -> [Option<WorldClock>; WORLD_CLOCK_SLOTS] {
        std::array::from_fn(|slot| {
            let from = |layer: &WorldClockLayer| {
                Some(WorldClock {
                    zone: layer.zones[slot].clone()?,
                    label: layer.labels[slot].clone(),
                })
            };
            from(config).or_else(|| from(settings))
        })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{WorldClock, WorldClockLayer, is_zone_id};
    use crate::config::store_from_text;

    #[test]
    fn zone_ids_read_as_written_and_others_are_refused() {
        for zone in ["Asia/Tokyo", "America/Argentina/Buenos_Aires", "Etc/GMT+3", "Tokyo Standard Time"] {
            assert!(is_zone_id(zone), "{zone}");
        }
        for zone in ["", "/Tokyo", "Asia/Tokyo;rm", "3/Tokyo", &"A".repeat(65)] {
            assert!(!is_zone_id(zone), "{zone}");
        }
    }

    #[test]
    fn the_clock_section_holds_two_places_and_their_labels() {
        let store = store_from_text(
            "[clock]\nworld_zone_1 = America/Toronto\nworld_label_1 = Montreal\n\
             world_zone_2 = not a zone!\nworld_label_2 = A label far longer than any place name\n",
        );
        let layer = &store.look().world_clocks;
        assert_eq!(layer.zones[0].as_deref(), Some("America/Toronto"));
        assert_eq!(layer.labels[0].as_deref(), Some("Montreal"));
        assert_eq!(layer.zones[1], None);
        assert_eq!(layer.labels[1].as_ref().map(|label| label.chars().count()), Some(24));
        let config = WorldClockLayer {
            zones: [None, Some("Asia/Tokyo".to_owned())],
            labels: [None, None],
        };
        let layered = WorldClockLayer::layered(&config, layer);
        assert_eq!(
            layered[0],
            Some(WorldClock {
                zone: "America/Toronto".to_owned(),
                label: Some("Montreal".to_owned())
            })
        );
        assert_eq!(layered[1].as_ref().map(|clock| clock.zone.as_str()), Some("Asia/Tokyo"));
    }
}
