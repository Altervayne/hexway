//! A zone from a file's own `VTIMEZONE`: each `STANDARD` and `DAYLIGHT` part
//! expanded by the repeat code into its onsets across the kept years, once,
//! then looked up by halving. A part that does not read makes the zone
//! unusable, so its events are flagged rather than placed by a half rule.

// -- Crate Imports --
use super::budget::Budget;
use super::civil::{CivilDate, SECONDS_PER_DAY, WallTime};
use super::ics::ZoneRecord;
use super::recurrence::{Expanded, RuleEnd, WallRange, expand_rule, parse_rule};
use super::zone::ZoneRules;

/// A file's zone, as the instants its offset changes at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileZone {
    /// Each change's instant and the offset from then on, in order.
    changes: Vec<(i64, i32)>,
    /// The offset before the first change.
    initial: i32,
}

impl FileZone {
    /// The zone `record` describes, when every part of it reads.
    pub fn build(record: &ZoneRecord, budget: &mut Budget<'_>) -> Option<FileZone> {
        let last = CivilDate::new(2200, 12, 31)?.day_number() * SECONDS_PER_DAY;
        let mut changes: Vec<(i64, i32, i32)> = Vec::new();
        for observance in &record.observances {
            let (Some(start), Some(from), Some(to)) =
                (observance.start, observance.offset_from, observance.offset_to)
            else {
                return None;
            };
            let mut onsets = observance.extra_onsets.clone();
            match &observance.rule {
                Some(text) => {
                    let rule = parse_rule(text).ok()?;
                    let until = rule.until.map(|end| match end {
                        RuleEnd::Date(day) => (day + 1) * SECONDS_PER_DAY - 1,
                        RuleEnd::Utc(instant) => instant + i64::from(from),
                        RuleEnd::Wall(wall) => wall,
                    });
                    let keep = WallRange { first: start, last };
                    match expand_rule(&rule, start, until, keep, budget) {
                        Expanded::Starts(starts) => onsets.extend(starts),
                        Expanded::TooManySteps | Expanded::OutOfTime => return None,
                    }
                }
                None => onsets.push(start),
            }
            changes.extend(
                onsets
                    .into_iter()
                    .filter(|onset| WallTime::from_wall_seconds(*onset).is_some())
                    .map(|onset| (onset - i64::from(from), from, to)),
            );
        }
        changes.sort_unstable();
        let initial = changes.first().map(|(_, from, _)| *from)?;
        Some(FileZone {
            changes: changes.into_iter().map(|(at, _, to)| (at, to)).collect(),
            initial,
        })
    }
}

impl ZoneRules for FileZone {
    fn offset_at(&self, instant: i64) -> i32 {
        match self.changes.partition_point(|(at, _)| *at <= instant) {
            0 => self.initial,
            after => self.changes[after - 1].1,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::FileZone;
    use crate::calendar::budget::Budget;
    use crate::calendar::ics::ZoneRecord;
    use crate::calendar::test_support::{StoppedClock, paris_record, wall};
    use crate::calendar::reader_time::instant_of_wall;
    use crate::calendar::zone::ZoneRules;
    use std::time::Duration;

    #[test]
    fn a_files_zone_changes_on_its_rules_onsets() {
        let mut budget = Budget::new(&StoppedClock, Duration::from_secs(2));
        let zone = FileZone::build(&paris_record(), &mut budget).expect("a zone");
        let summer = instant_of_wall(&zone, wall(2026, 7, 1, 10, 0));
        assert_eq!(zone.offset_at(summer), 7200);
        let winter = instant_of_wall(&zone, wall(2026, 12, 1, 10, 0));
        assert_eq!(zone.offset_at(winter), 3600);
        // 29 March 2026, 02:00 local standard time is 01:00 UTC.
        assert_eq!(zone.offset_at(wall(2026, 3, 29, 1, 0) - 1), 3600);
        assert_eq!(zone.offset_at(wall(2026, 3, 29, 1, 0)), 7200);
        assert_eq!(zone.offset_at(0), 3600, "before the first onset");
    }

    #[test]
    fn a_part_that_does_not_read_makes_the_zone_unusable() {
        let mut budget = Budget::new(&StoppedClock, Duration::from_secs(2));
        let mut broken = paris_record();
        broken.observances[0].offset_to = None;
        assert!(FileZone::build(&broken, &mut budget).is_none());
        let mut hostile = paris_record();
        hostile.observances[0].rule = Some("FREQ=DAILY".to_owned());
        hostile.observances[0].start = Some(wall(1900, 1, 1, 3, 0));
        assert!(FileZone::build(&hostile, &mut budget).is_none(), "past the step cap");
        assert!(FileZone::build(&ZoneRecord::default(), &mut budget).is_none());
    }
}
