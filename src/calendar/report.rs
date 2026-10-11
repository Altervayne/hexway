//! What a read skipped and why, as counts with the first line each reason
//! met, and the text type every event's words are kept in. A report carries
//! no value from the file and no path, and the text type prints its length
//! where `Debug` would print the words, so a stray `{:?}` cannot carry a
//! meeting's title to stderr.

// -- Std Imports --
use std::collections::BTreeMap;
use std::fmt;

/// Why something in a file was left out or marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Skip {
    /// A logical line over the length cap.
    LongLine,
    /// A line with no `:`.
    NoColon,
    /// A component nested past the depth cap, skipped to its end.
    TooDeep,
    /// Events past the per-file cap.
    TooManyEvents,
    /// Properties past the per-component cap.
    TooManyProperties,
    /// `EXDATE` or `RDATE` values past the per-event cap.
    TooManyDates,
    /// An event with no readable start.
    NoStart,
    /// A value that does not read.
    BadValue,
    /// A second `RRULE` on one event.
    SecondRule,
    /// A `PERIOD` value in an `RDATE`.
    PeriodDate,
    /// `RANGE=THISANDFUTURE`, read as this instance only.
    ThisAndFuture,
    /// An `END` that matches no open component.
    StrayEnd,
    /// A component still open where the file ends.
    OpenAtEnd,
    /// A repeat rule outside the subset or malformed: the first instance
    /// only.
    UnreadRule,
    /// A zone no provider and no `VTIMEZONE` knows: read as floating.
    UnknownZone,
    /// A repeat that took more than its step cap: its instances dropped.
    TooManySteps,
    /// Instances past the cap on what a read keeps.
    TooManyOccurrences,
}

/// The skips of one read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadReport {
    /// Each reason's count and the first line it met, 0 when no line.
    counts: BTreeMap<Skip, (u32, usize)>,
}

impl ReadReport {
    pub fn note(&mut self, skip: Skip, line: usize) {
        let entry = self.counts.entry(skip).or_insert((0, line));
        entry.0 = entry.0.saturating_add(1);
    }

    pub fn count(&self, skip: Skip) -> u32 {
        self.counts.get(&skip).map_or(0, |(count, _)| *count)
    }

    pub fn first_line(&self, skip: Skip) -> Option<usize> {
        self.counts.get(&skip).map(|(_, line)| *line)
    }

    pub fn is_clean(&self) -> bool {
        self.counts.is_empty()
    }

    /// Fold `other`'s counts into this one.
    pub fn absorb(&mut self, other: &ReadReport) {
        for (skip, (count, line)) in &other.counts {
            let entry = self.counts.entry(*skip).or_insert((0, *line));
            entry.0 = entry.0.saturating_add(*count);
        }
    }
}

// ################
// # Private text #
// ################

/// Words from a calendar file: shown on screen, never written or printed.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct PrivateText(String);

impl PrivateText {
    pub fn new(text: String) -> PrivateText {
        PrivateText(text)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for PrivateText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "PrivateText({} characters)", self.0.chars().count())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PrivateText, ReadReport, Skip};

    #[test]
    fn a_report_counts_each_reason_with_its_first_line() {
        let mut report = ReadReport::default();
        report.note(Skip::NoColon, 7);
        report.note(Skip::NoColon, 9);
        report.note(Skip::BadValue, 3);
        assert_eq!(report.count(Skip::NoColon), 2);
        assert_eq!(report.first_line(Skip::NoColon), Some(7));
        assert_eq!(report.count(Skip::LongLine), 0);
        let mut total = ReadReport::default();
        total.absorb(&report);
        total.absorb(&report);
        assert_eq!(total.count(Skip::BadValue), 2);
        assert!(!total.is_clean() && ReadReport::default().is_clean());
    }

    #[test]
    fn private_text_prints_its_length_and_never_its_words() {
        let text = PrivateText::new("Dentist at 4".to_owned());
        let printed = format!("{text:?}");
        assert!(!printed.contains("Dentist"));
        assert!(printed.contains("12"));
        assert_eq!(text.as_str(), "Dentist at 4");
    }
}
