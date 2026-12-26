//! The coloured inks as they are written: an accent on its own wash, an alert
//! under the pointer. Without glass each is the role it is named for; a
//! material moves it until the words read.

// -- Crate Imports --
use super::palette::Palette;
use crate::render::color::Color;

/// What words in a colour, and words on one, are written in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WrittenInks {
    /// The accent on its own wash and on a plate over the screen's content.
    pub accent: Color,
    /// The alert colour on a button, at rest, hovered and pressed.
    pub critical: Color,
    /// On a fill of the alert colour.
    pub on_critical: Color,
    /// A paused recording, said in words.
    pub recording_paused: Color,
}

impl WrittenInks {
    /// The roles themselves, `accent` being the one drawn on `base`.
    pub(super) const fn plain(accent: Color, base: &Palette) -> WrittenInks {
        WrittenInks::of(accent, base.status_critical, base.text_primary, base.recording_paused)
    }

    pub(super) const fn of(accent: Color, critical: Color, on_critical: Color, recording_paused: Color) -> WrittenInks {
        WrittenInks { accent, critical, on_critical, recording_paused }
    }
}
