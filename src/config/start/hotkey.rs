//! The Start hotkey's value: a chord such as `ctrl+shift+space`, or `none`.
//! A chord must hold Ctrl or Alt (an F key may stand alone), and never the Win
//! key, which stays Explorer's. Ctrl+Alt with a letter or a digit is refused:
//! on layouts with AltGr (French AZERTY, German, Polish) AltGr arrives as
//! Ctrl+Alt, so such a chord would steal a character in every app.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};

// #########
// # Chord #
// #########

/// The key a chord ends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyKey {
    /// An ASCII letter, upper case.
    Letter(u8),
    Digit(u8),
    /// F1 to F24.
    Function(u8),
    Space,
}

/// A valid hotkey chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotkeyChord {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: HotkeyKey,
}

impl HotkeyChord {
    /// The chord Start opens with when nothing sets one.
    pub const DEFAULT: HotkeyChord = HotkeyChord {
        control: true,
        alt: false,
        shift: true,
        key: HotkeyKey::Space,
    };
}

impl Display for HotkeyChord {
    /// The chord as a person reads it: `Ctrl+Shift+Space`.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        for (held, name) in [
            (self.control, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if held {
                formatter.write_str(name)?;
            }
        }
        match self.key {
            HotkeyKey::Letter(letter) | HotkeyKey::Digit(letter) => {
                write!(formatter, "{}", letter as char)
            }
            HotkeyKey::Function(number) => write!(formatter, "F{number}"),
            HotkeyKey::Space => formatter.write_str("Space"),
        }
    }
}

/// What the hotkey key holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeySetting {
    /// No hotkey: Start opens from the bar only.
    Off,
    Chord(HotkeyChord),
}

impl HotkeySetting {
    pub const DEFAULT: HotkeySetting = HotkeySetting::Chord(HotkeyChord::DEFAULT);

    /// Parse a written value, naming what a valid one looks like when it is not.
    pub(in crate::config) fn parse(raw_value: &str) -> Result<HotkeySetting, &'static str> {
        const EXPECTED: &str = "none, or a chord with ctrl or alt such as ctrl+shift+space \
                                (never win, and never ctrl+alt with a letter or a digit)";
        let value = raw_value.trim();
        if value.eq_ignore_ascii_case("none") || value.eq_ignore_ascii_case("off") {
            return Ok(HotkeySetting::Off);
        }
        let mut chord = (false, false, false, None);
        for token in value.split('+').map(str::trim) {
            let lower = token.to_ascii_lowercase();
            match lower.as_str() {
                "ctrl" | "control" if !chord.0 => chord.0 = true,
                "alt" if !chord.1 => chord.1 = true,
                "shift" if !chord.2 => chord.2 = true,
                _ if chord.3.is_none() => chord.3 = Some(parse_key(&lower).ok_or(EXPECTED)?),
                _ => return Err(EXPECTED),
            }
        }
        let (control, alt, shift, key) = chord;
        let key = key.ok_or(EXPECTED)?;
        let character_key = matches!(key, HotkeyKey::Letter(_) | HotkeyKey::Digit(_));
        let function_key = matches!(key, HotkeyKey::Function(_));
        if (control && alt && character_key) || !(control || alt || function_key) {
            return Err(EXPECTED);
        }
        Ok(HotkeySetting::Chord(HotkeyChord {
            control,
            alt,
            shift,
            key,
        }))
    }
}

/// The key a lower-case token names. `win` names none, so it is refused.
fn parse_key(token: &str) -> Option<HotkeyKey> {
    let bytes = token.as_bytes();
    match bytes {
        [letter] if letter.is_ascii_lowercase() => {
            Some(HotkeyKey::Letter(letter.to_ascii_uppercase()))
        }
        [digit] if digit.is_ascii_digit() => Some(HotkeyKey::Digit(*digit)),
        _ if token == "space" => Some(HotkeyKey::Space),
        [b'f', digits @ ..] if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) => {
            let number: u8 = token[1..].parse().ok()?;
            (1..=24)
                .contains(&number)
                .then_some(HotkeyKey::Function(number))
        }
        _ => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HotkeyChord, HotkeyKey, HotkeySetting};

    fn chord(value: &str) -> Option<HotkeyChord> {
        match HotkeySetting::parse(value) {
            Ok(HotkeySetting::Chord(chord)) => Some(chord),
            _ => None,
        }
    }

    #[test]
    fn the_default_chord_reads_back_from_its_text() {
        assert_eq!(chord("ctrl+shift+space"), Some(HotkeyChord::DEFAULT));
        assert_eq!(chord(" Ctrl + Shift + SPACE "), Some(HotkeyChord::DEFAULT));
        assert_eq!(HotkeyChord::DEFAULT.to_string(), "Ctrl+Shift+Space");
        assert_eq!(HotkeySetting::parse("none"), Ok(HotkeySetting::Off));
    }

    #[test]
    fn altgr_clashes_the_win_key_and_bare_keys_are_refused() {
        for value in [
            "ctrl+alt+e",
            "ctrl+alt+0",
            "win+s",
            "ctrl+win+s",
            "space",
            "shift+a",
            "a",
            "ctrl+",
            "ctrl+ctrl+a",
            "ctrl+a+b",
            "ctrl+f25",
            "ctrl+f0",
            "",
        ] {
            assert!(HotkeySetting::parse(value).is_err(), "{value:?}");
        }
    }

    #[test]
    fn safe_chords_are_allowed() {
        assert_eq!(
            chord("ctrl+alt+space").map(|chord| chord.key),
            Some(HotkeyKey::Space)
        );
        assert_eq!(
            chord("ctrl+alt+f5").map(|chord| chord.key),
            Some(HotkeyKey::Function(5))
        );
        assert_eq!(
            chord("ctrl+shift+k").map(|chord| chord.key),
            Some(HotkeyKey::Letter(b'K'))
        );
        assert_eq!(
            chord("alt+3").map(|chord| chord.key),
            Some(HotkeyKey::Digit(b'3'))
        );
        assert_eq!(
            chord("f13").map(|chord| chord.key),
            Some(HotkeyKey::Function(13))
        );
        assert_eq!(
            chord("shift+f13").map(|chord| chord.to_string()),
            Some("Shift+F13".to_owned())
        );
    }
}
