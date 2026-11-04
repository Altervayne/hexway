//! The words Hexsnap's keys take, each a closed set written as an English
//! token in every language: what the Snip entry opens, the capture kind and the capture mode.
//! A token reads ignoring ASCII case and is written in lower case.

/// What the Snip entry opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnipOpens {
    Hexsnap,
    Windows,
}

/// Whether a capture is a still or a recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureKind {
    Photo,
    Video,
}

/// What a capture takes: a region, one window, one screen, every screen
/// together, or the text in a region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureMode {
    Region,
    Window,
    Screen,
    AllScreens,
    Text,
}

pub(super) const SNIP_OPENS: [(SnipOpens, &str); 2] = [(SnipOpens::Hexsnap, "hexsnap"), (SnipOpens::Windows, "windows")];
pub(super) const CAPTURE_KINDS: [(CaptureKind, &str); 2] = [(CaptureKind::Photo, "photo"), (CaptureKind::Video, "video")];
pub(super) const CAPTURE_MODES: [(CaptureMode, &str); 5] = [
    (CaptureMode::Region, "region"),
    (CaptureMode::Window, "window"),
    (CaptureMode::Screen, "screen"),
    (CaptureMode::AllScreens, "all_screens"),
    (CaptureMode::Text, "text"),
];

/// The value a token names, ignoring ASCII case, or what a valid one is.
pub(super) fn parse_token<Value: Copy>(
    tokens: &[(Value, &'static str)],
    expected: &'static str,
) -> impl Fn(&str) -> Result<Value, &'static str> {
    move |raw_value| {
        tokens
            .iter()
            .find(|(_, token)| raw_value.eq_ignore_ascii_case(token))
            .map(|(value, _)| *value)
            .ok_or(expected)
    }
}

/// The token a value is written as.
fn token_of<Value: PartialEq>(tokens: &[(Value, &'static str)], value: &Value) -> &'static str {
    tokens
        .iter()
        .find(|(candidate, _)| candidate == value)
        .map_or("", |(_, token)| token)
}

impl SnipOpens {
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing writes the key from the app yet"))]
    pub fn token(self) -> &'static str {
        token_of(&SNIP_OPENS, &self)
    }
}

impl CaptureKind {
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing saves the last kind from the app yet"))]
    pub fn token(self) -> &'static str {
        token_of(&CAPTURE_KINDS, &self)
    }
}

impl CaptureMode {
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing saves the last mode from the app yet"))]
    pub fn token(self) -> &'static str {
        token_of(&CAPTURE_MODES, &self)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CAPTURE_KINDS, CAPTURE_MODES, CaptureKind, CaptureMode, SNIP_OPENS, SnipOpens, parse_token};

    #[test]
    fn every_token_reads_back_as_its_value_in_any_case() {
        for (opens, token) in SNIP_OPENS {
            assert_eq!(opens.token(), token);
            assert_eq!(parse_token(&SNIP_OPENS, "")(&token.to_ascii_uppercase()), Ok(opens));
        }
        for (mode, token) in CAPTURE_MODES {
            assert_eq!((mode.token(), parse_token(&CAPTURE_MODES, "")(token)), (token, Ok(mode)));
        }
        for (kind, token) in CAPTURE_KINDS {
            assert_eq!((kind.token(), parse_token(&CAPTURE_KINDS, "")(&token.to_ascii_uppercase())), (token, Ok(kind)));
        }
        assert_eq!([CaptureKind::Photo.token(), CaptureKind::Video.token()], ["photo", "video"]);
        assert_eq!(parse_token(&SNIP_OPENS, "hexsnap or windows")("snipping"), Err("hexsnap or windows"));
        assert_eq!([SnipOpens::Windows.token(), CaptureMode::AllScreens.token()], ["windows", "all_screens"]);
    }
}
