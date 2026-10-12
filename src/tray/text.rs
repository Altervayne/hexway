//! Another app's words as the tray keeps them: a tooltip as up to four
//! lines, the app's own line breaks kept, each line cleaned as `ShownText`;
//! a balloon's title and text on one line each; the sender's program path,
//! whose `Debug` prints a length, never the path.

// -- Std Imports --
use std::fmt::{self, Debug, Formatter};

// -- Crate Imports --
use crate::ui::copy::ShownText;

/// The most lines of a tooltip kept.
pub(super) const MOST_TIP_LINES: usize = 4;

/// The lines of a tooltip: split at its line breaks, each cleaned, empty
/// lines dropped, the first four kept.
pub(super) fn tip_lines(units: &[u16]) -> Vec<ShownText> {
    let text = String::from_utf16_lossy(units);
    text.split(['\n', '\r'])
        .map(ShownText::clean)
        .filter(|line| !line.is_empty())
        .take(MOST_TIP_LINES)
        .collect()
}

/// Text on one line, cleaned.
pub(super) fn one_line(units: &[u16]) -> ShownText {
    ShownText::clean(&String::from_utf16_lossy(units))
}

/// The program the sending process says it runs, as written, control
/// characters taken out. It names an app for a record, never shows.
#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct SenderPath(String);

impl SenderPath {
    pub(super) fn of(units: &[u16]) -> Option<SenderPath> {
        let path: String = String::from_utf16_lossy(units).chars().filter(|character| !character.is_control()).collect();
        let path = path.trim();
        (!path.is_empty()).then(|| SenderPath(path.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl Debug for SenderPath {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "SenderPath({} characters)", self.0.chars().count())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MOST_TIP_LINES, SenderPath, one_line, tip_lines};

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn a_tooltip_keeps_its_own_lines_up_to_four() {
        let lines = tip_lines(&wide("Sync\r\n2 files left\n\n\u{202E}Paused\nfour\nfive"));
        let shown: Vec<&str> = lines.iter().map(|line| line.as_str()).collect();
        assert_eq!(shown, ["Sync", "2 files left", "Paused", "four"]);
        assert_eq!(lines.len(), MOST_TIP_LINES);
    }

    #[test]
    fn a_balloon_line_is_one_line_and_an_unpaired_surrogate_never_panics() {
        assert_eq!(one_line(&wide("Done\nnow")).as_str(), "Done now");
        let broken = [0xD800, u16::from(b'x')];
        assert_eq!(one_line(&broken).as_str(), "\u{FFFD}x");
    }

    #[test]
    fn the_sender_path_prints_its_length_only() {
        let path = SenderPath::of(&wide("C:\\Secret\\app.exe\u{7}")).expect("a path");
        assert_eq!(path.as_str(), "C:\\Secret\\app.exe");
        let printed = format!("{path:?}");
        assert!(!printed.contains("Secret") && printed.contains("17"));
        assert_eq!(SenderPath::of(&wide("  ")), None);
    }
}
