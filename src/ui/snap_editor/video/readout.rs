//! The times the video editor shows, as plain text: frame-exact with
//! hundredths of a second (mm:ss.ff, the decimal mark of the language), a
//! ruler's whole seconds, and the empty time of a cut point not yet set.

/// `ms` as minutes, seconds and hundredths, with the hours in front from one
/// hour: `01:12.40`, `1:02:03.00`. A hundredth is cut, never rounded up, so
/// a time never reads past the frame it stands on.
pub fn time_text(ms: u64, decimal: char) -> String {
    let hundredths = ms / 10;
    let (seconds, hundredths) = (hundredths / 100, hundredths % 100);
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}{decimal}{hundredths:02}")
    } else {
        format!("{minutes:02}:{seconds:02}{decimal}{hundredths:02}")
    }
}

/// `ms` as seconds and hundredths, with no minutes: `4.12`, `75,30`. A
/// hundredth is cut, as in `time_text`.
pub fn seconds_text(ms: u64, decimal: char) -> String {
    let hundredths = ms / 10;
    format!("{}{decimal}{:02}", hundredths / 100, hundredths % 100)
}

/// What a cut point reads before it is set: the same shape, no figures.
pub fn empty_time(decimal: char) -> String {
    format!("--:--{decimal}--")
}

/// `ms` as the ruler labels it: minutes and whole seconds, with the hours in
/// front from one hour.
pub fn ruler_text(ms: u64) -> String {
    let seconds = ms / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes:02}:{seconds:02}") }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{empty_time, ruler_text, seconds_text, time_text};

    #[test]
    fn a_length_in_seconds_has_no_minutes_and_cuts_its_hundredths() {
        assert_eq!(seconds_text(4_120, '.'), "4.12");
        assert_eq!(seconds_text(75_309, ','), "75,30");
        assert_eq!(seconds_text(990, '.'), "0.99");
    }

    #[test]
    fn a_time_reads_minutes_seconds_and_hundredths_with_the_languages_mark() {
        assert_eq!(time_text(72_400, '.'), "01:12.40");
        assert_eq!(time_text(185_000, '.'), "03:05.00");
        assert_eq!(time_text(72_400, ','), "01:12,40");
        assert_eq!(time_text(0, '.'), "00:00.00");
    }

    #[test]
    fn a_hundredth_is_cut_not_rounded_and_an_hour_puts_its_figure_in_front() {
        assert_eq!(time_text(1_999, '.'), "00:01.99");
        assert_eq!(time_text(1_009, '.'), "00:01.00");
        assert_eq!(time_text(3_723_000, '.'), "1:02:03.00");
        assert_eq!(time_text(3_599_990, '.'), "59:59.99");
    }

    #[test]
    fn the_ruler_counts_whole_seconds_and_a_cut_point_not_set_has_the_same_shape_as_a_time() {
        assert_eq!(ruler_text(15_000), "00:15");
        assert_eq!(ruler_text(179_999), "02:59");
        assert_eq!(ruler_text(3_723_000), "1:02:03");
        assert_eq!(empty_time('.'), "--:--.--");
        assert_eq!(empty_time(','), "--:--,--");
        assert_eq!(empty_time('.').len(), time_text(0, '.').len());
    }
}
