//! Byte rates as short labels for a fixed slot, in the bar's own form: whole
//! kilobytes ("12K", "1K"), and megabytes or gigabytes with one decimal under
//! ten ("2.1M"). Never more than three figures and one unit letter, so the slot
//! never grows with the traffic. The received and sent lines take the
//! catalog's decimal mark ("dn 2,1M" in French).

// -- Crate Imports --
use super::telemetry_slot::{RECEIVED, SENT};
use crate::locale::Catalog;

/// Bytes per unit step.
const UNIT_STEP: f64 = 1024.0;
/// The largest figure shown before stepping up a unit.
const LARGEST_FIGURE: f64 = 999.0;

/// A byte-per-second rate as at most three figures and a unit letter.
pub(in crate::ui) fn format_rate_compact(bytes_per_second: u64) -> String {
    let kilobytes = bytes_per_second as f64 / UNIT_STEP;
    if kilobytes.round() <= LARGEST_FIGURE {
        return format!("{kilobytes:.0}K");
    }
    let mut value = kilobytes / UNIT_STEP;
    let mut unit = "M";
    if value.round() > LARGEST_FIGURE {
        value /= UNIT_STEP;
        unit = "G";
    }
    // A rate past the last unit's range reads as its ceiling.
    let value = value.min(LARGEST_FIGURE);
    if (value * 10.0).round() < 100.0 {
        format!("{value:.1}{unit}")
    } else {
        format!("{value:.0}{unit}")
    }
}

/// Every label the formatter can produce, for width checks.
#[cfg(test)]
pub(in crate::ui) fn every_rate_label() -> Vec<String> {
    let mut labels: Vec<String> = (0..=999).map(|figure| format!("{figure}K")).collect();
    for unit in ["M", "G"] {
        labels.extend((10..100).map(|tenths| format!("{}.{}{unit}", tenths / 10, tenths % 10)));
        labels.extend((10..=999).map(|figure| format!("{figure}{unit}")));
    }
    labels
}

/// The received and sent lines for `rates`, written with a point, in
/// `catalog`'s words and decimal mark.
pub(in crate::ui) fn network_lines(rates: &[String; 2], catalog: &Catalog) -> [String; 2] {
    [
        catalog.fill(RECEIVED, [&catalog.decimal_text(&rates[0])]),
        catalog.fill(SENT, [&catalog.decimal_text(&rates[1])]),
    ]
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{every_rate_label, format_rate_compact, network_lines};
    use crate::locale::Catalog;

    #[test]
    fn the_network_lines_take_the_language_words_and_decimal_mark() {
        let rates = ["2.1M".to_owned(), "12K".to_owned()];
        let french = Catalog::bundled("fr").expect("bundled");
        assert_eq!(network_lines(&rates, french), ["dn 2,1M", "up 12K"]);
        let english = network_lines(&rates, Catalog::english());
        assert_eq!(english[0].replace(',', "."), english[0]);
    }

    #[test]
    fn rates_read_as_the_bar_shows_them() {
        assert_eq!(format_rate_compact(0), "0K");
        assert_eq!(format_rate_compact(1_126), "1K");
        assert_eq!(format_rate_compact(12_698), "12K");
        assert_eq!(format_rate_compact(3_072), "3K");
        assert_eq!(format_rate_compact(41_165), "40K");
        assert_eq!(format_rate_compact(86_016), "84K");
        assert_eq!(format_rate_compact(1_023_475), "999K");
        assert_eq!(format_rate_compact(1_024_000), "1.0M");
        assert_eq!(format_rate_compact(2_202_009), "2.1M");
        assert_eq!(format_rate_compact(10_485_760), "10M");
        assert_eq!(format_rate_compact(u64::from(u32::MAX)), "4.0G");
        assert_eq!(format_rate_compact(u64::MAX), "999G");
    }

    #[test]
    fn every_rate_is_a_label_the_slot_was_sized_for() {
        let labels = every_rate_label();
        let mut rate = 1u64;
        while rate < u64::MAX / 4 {
            for probe in [rate - 1, rate, rate + rate / 3] {
                let text = format_rate_compact(probe);
                assert!(labels.contains(&text), "{probe}: {text}");
            }
            rate = rate * 3 / 2 + 1;
        }
    }
}
