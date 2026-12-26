//! The words Hexboard's keys and state take, each written as an English token
//! in every language. A token reads ignoring ASCII case and is written in
//! lower case.

// -- Crate Imports --
use crate::config::hexsnap::{parse_token, token_of};

const EXPECTED_PAUSE: &str = "off, on, or until a time in milliseconds";
const PAUSE_OFF: &str = "off";
const PAUSE_ON: &str = "on";
const PAUSE_UNTIL: &str = "until";

/// When the panel's rows are drawn without their previews.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HidePreviews {
    Presenting,
    Always,
    Never,
}

/// What the clipboard history action opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryOpens {
    Hexboard,
    Windows,
}

/// Which items the panel lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelFilter {
    All,
    Text,
    Links,
    Images,
    Files,
    Pinned,
}

/// Whether recording is paused: not, until it is resumed, or until a moment
/// in UTC milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    Off,
    On,
    Until(u64),
}

const HIDE_PREVIEWS: [(HidePreviews, &str); 3] =
    [(HidePreviews::Presenting, "presenting"), (HidePreviews::Always, "always"), (HidePreviews::Never, "never")];
const HISTORY_OPENS: [(HistoryOpens, &str); 2] = [(HistoryOpens::Hexboard, "hexboard"), (HistoryOpens::Windows, "windows")];
const PANEL_FILTERS: [(PanelFilter, &str); 6] = [
    (PanelFilter::All, "all"),
    (PanelFilter::Text, "text"),
    (PanelFilter::Links, "links"),
    (PanelFilter::Images, "images"),
    (PanelFilter::Files, "files"),
    (PanelFilter::Pinned, "pinned"),
];

impl HidePreviews {
    pub fn token(self) -> &'static str {
        token_of(&HIDE_PREVIEWS, &self)
    }

    pub(super) fn parse(raw_value: &str) -> Result<HidePreviews, &'static str> {
        parse_token(&HIDE_PREVIEWS, "presenting, always, or never")(raw_value)
    }
}

impl HistoryOpens {
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app chooses what opens yet"))]
    pub fn token(self) -> &'static str {
        token_of(&HISTORY_OPENS, &self)
    }

    pub(super) fn parse(raw_value: &str) -> Result<HistoryOpens, &'static str> {
        parse_token(&HISTORY_OPENS, "hexboard or windows")(raw_value)
    }
}

impl PanelFilter {
    pub fn token(self) -> &'static str {
        token_of(&PANEL_FILTERS, &self)
    }

    pub(super) fn parse(raw_value: &str) -> Result<PanelFilter, &'static str> {
        parse_token(&PANEL_FILTERS, "all, text, links, images, files, or pinned")(raw_value)
    }
}

impl Pause {
    /// Whichever of the two keeps recording off the longer.
    pub fn stricter(self, other: Pause) -> Pause {
        match (self, other) {
            (Pause::On, _) | (_, Pause::On) => Pause::On,
            (Pause::Until(one), Pause::Until(two)) => Pause::Until(one.max(two)),
            (Pause::Off, pause) | (pause, Pause::Off) => pause,
        }
    }

    pub fn text(self) -> String {
        match self {
            Pause::Off => PAUSE_OFF.to_owned(),
            Pause::On => PAUSE_ON.to_owned(),
            Pause::Until(moment) => format!("{PAUSE_UNTIL} {moment}"),
        }
    }

    pub(super) fn parse(raw_value: &str) -> Result<Pause, &'static str> {
        let mut words = raw_value.split_whitespace();
        let (first, second, rest) = (words.next().unwrap_or_default(), words.next(), words.next());
        match (second, rest) {
            (None, _) if first.eq_ignore_ascii_case(PAUSE_OFF) => Ok(Pause::Off),
            (None, _) if first.eq_ignore_ascii_case(PAUSE_ON) => Ok(Pause::On),
            (Some(moment), None) if first.eq_ignore_ascii_case(PAUSE_UNTIL) => {
                moment.parse().map(Pause::Until).map_err(|_| EXPECTED_PAUSE)
            }
            _ => Err(EXPECTED_PAUSE),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HIDE_PREVIEWS, HISTORY_OPENS, HidePreviews, HistoryOpens, PANEL_FILTERS, PanelFilter, Pause};

    #[test]
    fn every_token_reads_back_as_its_value_in_any_case() {
        for (value, token) in HIDE_PREVIEWS {
            assert_eq!((value.token(), HidePreviews::parse(&token.to_ascii_uppercase())), (token, Ok(value)));
        }
        for (value, token) in HISTORY_OPENS {
            assert_eq!((value.token(), HistoryOpens::parse(&token.to_ascii_uppercase())), (token, Ok(value)));
        }
        for (value, token) in PANEL_FILTERS {
            assert_eq!((value.token(), PanelFilter::parse(&token.to_ascii_uppercase())), (token, Ok(value)));
        }
    }

    #[test]
    fn a_pause_reads_its_three_forms_and_nothing_else() {
        for pause in [Pause::Off, Pause::On, Pause::Until(0), Pause::Until(1_766_400_000_000)] {
            assert_eq!(Pause::parse(&pause.text()), Ok(pause));
        }
        assert_eq!(Pause::parse("UNTIL   5"), Ok(Pause::Until(5)));
        for text in ["", "yes", "on 5", "until", "until soon", "until -1", "until 5 6"] {
            assert!(Pause::parse(text).is_err(), "{text:?}");
        }
    }
}
