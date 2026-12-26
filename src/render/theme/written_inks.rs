//! The coloured inks as they are written: an accent on its own wash, an alert
//! under the pointer. Each is the role it is named for, moved by a material
//! until the words read. Without glass they are moved the same way, where the
//! role itself falls short.

// -- Crate Imports --
use super::glass::{on_critical, read_on_grounds, washed};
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
    /// Those of a look without glass on `base`, `accent` being the one drawn
    /// there: the roles, each in the nearest shade that reads on every ground
    /// it is written on, and on an alert the first ink that does.
    pub(super) fn plain(accent: Color, base: &Palette) -> WrittenInks {
        let raised = [base.surface_raised, base.raised_top, base.raised_bottom];
        let buttons = [base.surface_control, base.plate_hover, base.surface_pressed];
        let critical = read_on_grounds(base.status_critical, base, &[raised, buttons].concat());
        let paused = read_on_grounds(base.recording_paused, base, &raised);
        let accent = read_on_grounds(accent, base, &washed(base, accent));
        WrittenInks::of(accent, critical, on_critical(base), paused)
    }

    pub(super) const fn of(accent: Color, critical: Color, on_critical: Color, recording_paused: Color) -> WrittenInks {
        WrittenInks { accent, critical, on_critical, recording_paused }
    }
}
