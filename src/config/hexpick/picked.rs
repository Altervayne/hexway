//! The times colours were picked: the `[picked]` section of Hexpick's
//! `history.ini`, one `RRGGBB = yyyy-mm-ddThh:mm:ssZ` line per colour, keyed
//! without its `#` because a line that starts with `#` reads as a comment.
//! The section is additive. A colour listed without a time shows in list
//! order and stays out of the timeline until it is picked again; a time for a
//! colour no longer listed is dropped at the next save; a build that does not
//! know the section keeps it, as it keeps every line it does not read. A
//! pick's instant is clamped to the years the calendar writes.

// -- Crate Imports --
use crate::config::HexColour;
use crate::config::ini::IniDocument;
use crate::config::module_history::writable_instant;
use crate::config::settings::StoreOperation;
use crate::config::state_file::{format_instant, parse_instant};

const SECTION_PICKED: &str = "picked";

/// When each colour was last picked, in seconds since 1970 UTC.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct PickedTimes {
    times: Vec<(HexColour, i64)>,
}

/// `at` as it is kept and written.
pub(super) fn clamped(at: i64) -> i64 {
    writable_instant(at)
}

/// The key of `colour`: its digits, never a leading `#`.
fn key_of(colour: HexColour) -> String {
    colour.canonical_text().trim_start_matches('#').to_owned()
}

impl PickedTimes {
    /// Every colour the section times; a line that is no colour or no
    /// instant is left out, and stays in the file.
    pub(super) fn from_document(document: &IniDocument) -> PickedTimes {
        let mut picked = PickedTimes::default();
        let entries = document.section(SECTION_PICKED).map(|section| section.entries()).unwrap_or_default();
        for entry in entries {
            if let (Some(colour), Some(at)) = (HexColour::parse(&entry.key), parse_instant(&entry.value)) {
                picked.set(colour, at);
            }
        }
        picked
    }

    pub(super) fn get(&self, colour: HexColour) -> Option<i64> {
        self.times.iter().find(|(kept, _)| *kept == colour).map(|(_, at)| *at)
    }

    /// `colour` picked at `at`, replacing any older time; a time already
    /// later, written by another program whose clock is ahead, stays, so no
    /// time goes backwards. The times stay in the colours' order, so two lists
    /// of the same times compare equal whatever order the lines were written in.
    pub(super) fn set(&mut self, colour: HexColour, at: i64) {
        let at = clamped(at);
        let order = |colour: &HexColour| (colour.red, colour.green, colour.blue);
        match self.times.binary_search_by_key(&order(&colour), |(kept, _)| order(kept)) {
            Ok(index) => self.times[index].1 = self.times[index].1.max(at),
            Err(index) => self.times.insert(index, (colour, at)),
        }
    }

    /// Keep the times of the colours in `listed` only.
    pub(super) fn retain_listed(&mut self, listed: &[HexColour]) {
        self.times.retain(|(colour, _)| listed.contains(colour));
    }

    /// The colours timed here and not in `kept`.
    pub(super) fn dropped_by(&self, kept: &PickedTimes) -> Vec<HexColour> {
        self.times.iter().map(|(colour, _)| *colour).filter(|colour| kept.get(*colour).is_none()).collect()
    }

    /// The operations that write these times and take out the keys of
    /// `dropped`.
    pub(super) fn operations(&self, dropped: &[HexColour]) -> Vec<StoreOperation> {
        let section = SECTION_PICKED.to_owned();
        let removals = dropped.iter().map(|colour| StoreOperation::RemoveKey { section: section.clone(), key: key_of(*colour) });
        let sets = self.times.iter().filter_map(|(colour, at)| {
            Some(StoreOperation::SetKey { section: section.clone(), key: key_of(*colour), value: format_instant(*at)? })
        });
        removals.chain(sets).collect()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PickedTimes, clamped, key_of};
    use crate::config::HexColour;
    use crate::config::decode::decode;
    use crate::config::ini::parse;

    const NOON: i64 = 1_794_567_123;

    fn colour(text: &str) -> HexColour {
        HexColour::parse(text).expect("a fixture colour")
    }

    fn read(text: &str) -> PickedTimes {
        let text = decode(text.as_bytes()).expect("fixture text decodes");
        PickedTimes::from_document(&parse(&text, &mut Vec::new()))
    }

    #[test]
    fn the_section_reads_by_colour_without_its_hash_and_skips_what_is_not_a_time() {
        let times = read("[picked]\nF28C28 = 2026-11-09T14:52:03Z\n3cc4d8 = 2026-11-09T14:52:04Z\nXYZ = 2026-11-09T14:52:05Z\n15120E = soon\n");
        assert_eq!(times.get(colour("#F28C28")), Some(1_794_235_923));
        assert_eq!(times.get(colour("#3CC4D8")), Some(1_794_235_924), "any case reads");
        assert_eq!(times.get(colour("#15120E")), None, "no time reads as no time");
        assert_eq!(read("[history]\ncolours = #111111\n"), PickedTimes::default());
    }

    #[test]
    fn a_key_never_starts_with_a_hash() {
        for text in ["#000000", "#F28C28", "#FFFFFF"] {
            let key = key_of(colour(text));
            assert!(!key.starts_with('#') && key.len() == 6, "{key}");
        }
    }

    #[test]
    fn a_repeat_replaces_the_time_and_an_instant_out_of_range_is_clamped() {
        let mut times = PickedTimes::default();
        times.set(colour("#111111"), NOON);
        times.set(colour("#111111"), NOON + 5);
        assert_eq!(times.get(colour("#111111")), Some(NOON + 5));
        times.set(colour("#222222"), i64::MAX);
        times.set(colour("#333333"), i64::MIN);
        assert_eq!(times.get(colour("#222222")), Some(clamped(i64::MAX)));
        assert_eq!(times.get(colour("#333333")), Some(clamped(i64::MIN)));
        assert!(times.operations(&[]).len() == 3, "every time is writable, none skipped");
    }
}
