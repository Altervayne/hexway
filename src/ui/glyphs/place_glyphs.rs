//! The glyphs of the person's places, on the same 20-unit canvas as the
//! rest: This PC, the personal folder, Downloads, Documents, Pictures, Music
//! and Videos; Show desktop, drawn apart from This PC (the screen with its
//! windows going down to the bar); and the mark of an item shown away from
//! the row it lives in.

// -- Crate Imports --
use crate::render::{Glyph, GlyphStep};

use GlyphStep::{Arc, Close, Line, Move};

/// A clockwise half arc of radius `r` to `(x, y)`.
const fn half(x: f32, y: f32, r: f32) -> GlyphStep {
    Arc {
        x,
        y,
        radius: r,
        clockwise: true,
        large: false,
    }
}

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph {
        canvas: 20.0,
        steps,
        parts: &[],
    }
}

/// A screen on its foot beside a tower.
pub(in crate::ui) const THIS_PC: Glyph = glyph(&[
    Move(2.5, 4.5),
    Line(12.5, 4.5),
    Line(12.5, 12.5),
    Line(2.5, 12.5),
    Close,
    Move(7.5, 12.5),
    Line(7.5, 15.5),
    Move(4.5, 15.5),
    Line(10.5, 15.5),
    Move(14.5, 4.5),
    Line(17.5, 4.5),
    Line(17.5, 15.5),
    Line(14.5, 15.5),
    Close,
    Move(15.5, 7.5),
    Line(16.5, 7.5),
]);

/// A folder holding a person.
pub(in crate::ui) const USER_FOLDER: Glyph = glyph(&[
    Move(2.5, 5.0),
    Line(7.5, 5.0),
    Line(9.0, 6.5),
    Line(17.5, 6.5),
    Line(17.5, 16.5),
    Line(2.5, 16.5),
    Close,
    Move(8.5, 10.25),
    half(11.5, 10.25, 1.5),
    half(8.5, 10.25, 1.5),
    Move(7.0, 15.0),
    half(13.0, 15.0, 3.0),
]);

/// An arrow down into a tray.
pub(in crate::ui) const DOWNLOADS: Glyph = glyph(&[
    Move(10.0, 2.5),
    Line(10.0, 12.0),
    Move(6.0, 8.0),
    Line(10.0, 12.0),
    Line(14.0, 8.0),
    Move(3.5, 13.0),
    Line(3.5, 16.5),
    Line(16.5, 16.5),
    Line(16.5, 13.0),
]);

/// A page with its corner folded, over another.
pub(in crate::ui) const DOCUMENTS: Glyph = glyph(&[
    Move(6.5, 2.5),
    Line(12.0, 2.5),
    Line(15.5, 6.0),
    Line(15.5, 15.0),
    Line(6.5, 15.0),
    Close,
    Move(12.0, 2.5),
    Line(12.0, 6.0),
    Line(15.5, 6.0),
    Move(4.5, 5.0),
    Line(4.5, 17.5),
    Line(13.0, 17.5),
]);

/// A frame holding hills and a sun.
pub(in crate::ui) const PICTURES: Glyph = glyph(&[
    Move(2.5, 4.0),
    Line(17.5, 4.0),
    Line(17.5, 16.0),
    Line(2.5, 16.0),
    Close,
    Move(2.5, 13.5),
    Line(7.0, 9.0),
    Line(10.5, 12.5),
    Line(12.5, 10.5),
    Line(17.5, 15.5),
    Move(12.0, 7.25),
    half(14.5, 7.25, 1.25),
    half(12.0, 7.25, 1.25),
]);

/// Two notes joined by a beam.
pub(in crate::ui) const MUSIC: Glyph = glyph(&[
    Move(7.5, 15.0),
    half(3.5, 15.0, 2.0),
    half(7.5, 15.0, 2.0),
    Move(7.5, 15.0),
    Line(7.5, 4.0),
    Line(16.0, 2.5),
    Line(16.0, 13.0),
    Move(16.0, 13.0),
    half(12.0, 13.0, 2.0),
    half(16.0, 13.0, 2.0),
]);

/// A screen with a play mark.
pub(in crate::ui) const VIDEOS: Glyph = glyph(&[
    Move(2.5, 4.5),
    Line(17.5, 4.5),
    Line(17.5, 15.5),
    Line(2.5, 15.5),
    Close,
    Move(8.5, 7.5),
    Line(13.0, 10.0),
    Line(8.5, 12.5),
    Close,
]);

/// A screen whose windows go down to the bar under it.
pub(in crate::ui) const SHOW_DESKTOP: Glyph = glyph(&[
    Move(2.5, 3.5),
    Line(17.5, 3.5),
    Line(17.5, 13.5),
    Line(2.5, 13.5),
    Close,
    Move(10.0, 6.0),
    Line(10.0, 11.0),
    Move(7.5, 8.5),
    Line(10.0, 11.0),
    Line(12.5, 8.5),
    Move(4.5, 16.5),
    Line(15.5, 16.5),
]);

/// An arrow down to a line: an item shown away from the row it lives in.
pub(in crate::ui) const VISIT: Glyph = glyph(&[
    Move(10.0, 3.0),
    Line(10.0, 13.0),
    Move(6.0, 9.0),
    Line(10.0, 13.0),
    Line(14.0, 9.0),
    Move(4.0, 17.0),
    Line(16.0, 17.0),
]);
