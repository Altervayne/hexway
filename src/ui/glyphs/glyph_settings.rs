//! The glyphs the settings app adds: a window, a keyboard, a honeycomb for
//! hives, the Windows taskbar and the info button's mark, on the same 20-unit
//! canvas as the rest. Hexway's own entries show the logo.

// -- Crate Imports --
use crate::render::{Glyph, GlyphStep};

use GlyphStep::{Arc, Close, Line, Move};

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph {
        canvas: 20.0,
        steps,
        parts: &[],
    }
}

pub(in crate::ui) const WINDOW: Glyph = glyph(&[
    Move(3.0, 4.5),
    Line(17.0, 4.5),
    Line(17.0, 15.5),
    Line(3.0, 15.5),
    Close,
    Move(3.0, 7.5),
    Line(17.0, 7.5),
]);

/// A calendar page with its two rings.
pub(in crate::ui) const CALENDAR: Glyph = glyph(&[
    Move(3.0, 4.5),
    Line(17.0, 4.5),
    Line(17.0, 17.0),
    Line(3.0, 17.0),
    Close,
    Move(3.0, 8.5),
    Line(17.0, 8.5),
    Move(7.0, 2.5),
    Line(7.0, 5.5),
    Move(13.0, 2.5),
    Line(13.0, 5.5),
]);

pub(in crate::ui) const KEYBOARD: Glyph = glyph(&[
    Move(2.5, 5.5),
    Line(17.5, 5.5),
    Line(17.5, 14.5),
    Line(2.5, 14.5),
    Close,
    Move(5.5, 8.5),
    Line(6.5, 8.5),
    Move(9.5, 8.5),
    Line(10.5, 8.5),
    Move(13.5, 8.5),
    Line(14.5, 8.5),
    Move(6.5, 11.5),
    Line(13.5, 11.5),
]);

/// Two hexagons side by side: a hive.
pub(in crate::ui) const HONEYCOMB: Glyph = glyph(&[
    Move(1.5, 10.0),
    Line(3.5, 6.5),
    Line(7.5, 6.5),
    Line(9.5, 10.0),
    Line(7.5, 13.5),
    Line(3.5, 13.5),
    Close,
    Move(10.5, 10.0),
    Line(12.5, 6.5),
    Line(16.5, 6.5),
    Line(18.5, 10.0),
    Line(16.5, 13.5),
    Line(12.5, 13.5),
    Close,
]);

/// A screen with its bar along the foot and the Start cell at its end.
pub(in crate::ui) const TASKBAR: Glyph = glyph(&[
    Move(2.5, 3.5),
    Line(17.5, 3.5),
    Line(17.5, 16.5),
    Line(2.5, 16.5),
    Close,
    Move(2.5, 12.5),
    Line(17.5, 12.5),
    Move(6.5, 12.5),
    Line(6.5, 16.5),
]);

/// A block standing on a corner, its three near faces: the modules.
pub(in crate::ui) const MODULES: Glyph = glyph(&[
    Move(10.0, 2.5),
    Line(16.5, 6.25),
    Line(16.5, 13.75),
    Line(10.0, 17.5),
    Line(3.5, 13.75),
    Line(3.5, 6.25),
    Close,
    Move(3.5, 6.25),
    Line(10.0, 10.0),
    Line(16.5, 6.25),
    Move(10.0, 10.0),
    Line(10.0, 17.5),
]);

/// A ring from two arcs, a stem and its dot: what an info button opens.
pub(in crate::ui) const INFO: Glyph = glyph(&[
    Move(3.0, 10.0),
    Arc {
        x: 17.0,
        y: 10.0,
        radius: 7.0,
        clockwise: true,
        large: false,
    },
    Arc {
        x: 3.0,
        y: 10.0,
        radius: 7.0,
        clockwise: true,
        large: false,
    },
    Move(10.0, 9.0),
    Line(10.0, 13.5),
    Move(10.0, 6.4),
    Line(10.0, 6.6),
]);
