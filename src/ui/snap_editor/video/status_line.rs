//! The status bar's line over a video: how many cuts were made, how much
//! time they removed and how long what is left runs, so the result's length
//! is always in view.

// -- Crate Imports --
use super::readout::time_text;
use super::timeline::gaps;
use crate::locale::Catalog;
use crate::screen_tools::KeptRanges;
use crate::ui::copy::{VIDEO_CUTS, VIDEO_NO_CUTS};

/// The line for `kept`: its cuts, the time they removed and the result.
pub(in crate::ui::snap_editor) fn cuts_line(kept: &KeptRanges, catalog: &Catalog) -> String {
    let decimal = catalog.decimal();
    let removed = time_text(kept.duration_ms() - kept.output_ms(), decimal);
    let result = time_text(kept.output_ms(), decimal);
    match gaps(kept).len() {
        0 => catalog.fill(VIDEO_NO_CUTS, [&result]),
        cuts => catalog.count(VIDEO_CUTS, cuts, [&removed, &result]),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::cuts_line;
    use crate::locale::Catalog;
    use crate::screen_tools::KeptRanges;

    fn kept() -> KeptRanges {
        KeptRanges::whole(185_000).expect("a recording")
    }

    #[test]
    fn one_cut_says_how_much_it_removed_and_how_long_the_result_is() {
        let cut = kept().cut(20_000, 38_000).expect("a cut");
        assert_eq!(cuts_line(&cut, Catalog::english()), "1 cut - 00:18.00 removed - result 02:47.00");
    }

    #[test]
    fn a_recording_not_cut_still_says_its_length_and_cuts_are_counted_as_gaps() {
        assert_eq!(cuts_line(&kept(), Catalog::english()), "No cuts - result 03:05.00");
        let trimmed = kept().cut(20_000, 38_000).and_then(|cut| cut.cut(0, 5_000)).and_then(|cut| cut.cut(180_000, 185_000)).expect("cuts");
        assert_eq!(cuts_line(&trimmed, Catalog::english()), "3 cuts - 00:28.00 removed - result 02:37.00");
        let joined = kept().cut(10_000, 20_000).and_then(|cut| cut.cut(15_000, 30_000)).expect("cuts");
        assert_eq!(cuts_line(&joined, Catalog::english()), "1 cut - 00:20.00 removed - result 02:45.00", "two cuts that meet are one gap");
    }

    #[test]
    fn french_agrees_the_word_for_removed_with_the_count_and_keeps_its_decimal_comma() {
        let french = Catalog::bundled("fr").expect("French is bundled");
        let one = kept().cut(20_000, 38_000).expect("a cut");
        assert_eq!(cuts_line(&one, french), "1\u{a0}coupe - 00:18,00 retir\u{e9}e - r\u{e9}sultat 02:47,00", "French binds a count to its noun");
        let two = one.cut(100_000, 110_000).expect("a cut");
        assert_eq!(cuts_line(&two, french), "2\u{a0}coupes - 00:28,00 retir\u{e9}es - r\u{e9}sultat 02:37,00");
        assert_eq!(cuts_line(&kept(), french), "Aucune coupe - r\u{e9}sultat 03:05,00");
    }
}
