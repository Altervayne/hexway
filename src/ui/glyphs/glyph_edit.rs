//! The glyphs arranging draws: the pencil, plus and close, the check, the
//! pin, the folder, the open-elsewhere arrow, "more", a group and a label,
//! undo and redo, the chevrons, the way back and the letters button, on the
//! same 20-unit canvas as Start's other glyphs.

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

/// An arc of radius `r` to `(x, y)`, the short way round.
const fn arc(x: f32, y: f32, r: f32, clockwise: bool) -> GlyphStep {
    Arc {
        x,
        y,
        radius: r,
        clockwise,
        large: false,
    }
}

pub(in crate::ui) const PENCIL: Glyph = glyph(&[
    Move(4.0, 16.0),
    Line(4.5, 12.5),
    Line(13.0, 4.0),
    Line(16.0, 7.0),
    Line(7.5, 15.5),
    Close,
    Move(11.0, 6.0),
    Line(14.0, 9.0),
]);

pub(in crate::ui) const PLUS: Glyph = glyph(&[
    Move(10.0, 4.0),
    Line(10.0, 16.0),
    Move(4.0, 10.0),
    Line(16.0, 10.0),
]);

pub(in crate::ui) const CLOSE: Glyph = glyph(&[
    Move(5.0, 5.0),
    Line(15.0, 15.0),
    Move(15.0, 5.0),
    Line(5.0, 15.0),
]);

pub(in crate::ui) const CHECK: Glyph = glyph(&[Move(4.0, 10.5), Line(8.0, 14.5), Line(16.0, 6.0)]);

pub(in crate::ui) const PIN: Glyph = glyph(&[
    Move(7.0, 3.5),
    Line(13.0, 3.5),
    Move(8.0, 3.5),
    Line(8.0, 8.5),
    Line(5.5, 11.5),
    Line(14.5, 11.5),
    Line(12.0, 8.5),
    Line(12.0, 3.5),
    Move(10.0, 11.5),
    Line(10.0, 16.5),
]);

pub(in crate::ui) const FOLDER: Glyph = glyph(&[
    Move(3.5, 6.0),
    Line(8.0, 6.0),
    Line(9.5, 7.5),
    Line(16.5, 7.5),
    Line(16.5, 15.0),
    Line(3.5, 15.0),
    Close,
]);

pub(in crate::ui) const EXTERNAL: Glyph = glyph(&[
    Move(11.0, 4.0),
    Line(16.0, 4.0),
    Line(16.0, 9.0),
    Move(16.0, 4.0),
    Line(9.0, 11.0),
    Move(14.0, 12.0),
    Line(14.0, 16.0),
    Line(4.0, 16.0),
    Line(4.0, 6.0),
    Line(8.0, 6.0),
]);

pub(in crate::ui) const MORE: Glyph = glyph(&[
    Move(4.5, 10.0),
    Line(5.5, 10.0),
    Move(9.5, 10.0),
    Line(10.5, 10.0),
    Move(14.5, 10.0),
    Line(15.5, 10.0),
]);

/// A frame holding four: a group. Its dots end as "more"'s do, round or
/// square with the finish.
pub(in crate::ui) const GROUP: Glyph = glyph(&[
    Move(3.0, 3.0),
    Line(17.0, 3.0),
    Line(17.0, 17.0),
    Line(3.0, 17.0),
    Close,
    Move(7.0, 7.5),
    Line(8.0, 7.5),
    Move(12.0, 7.5),
    Line(13.0, 7.5),
    Move(7.0, 12.5),
    Line(8.0, 12.5),
    Move(12.0, 12.5),
    Line(13.0, 12.5),
]);

/// A heading and its rule: a label.
pub(in crate::ui) const SECTION: Glyph = glyph(&[
    Move(3.0, 6.0),
    Line(11.0, 6.0),
    Move(7.0, 6.0),
    Line(7.0, 14.0),
    Move(12.5, 11.0),
    Line(17.0, 11.0),
]);

/// A panel under two tabs: a tab panel.
pub(in crate::ui) const TABS: Glyph = glyph(&[
    Move(2.5, 16.5),
    Line(2.5, 4.0),
    Line(9.0, 4.0),
    Line(9.0, 7.5),
    Line(17.5, 7.5),
    Line(17.5, 16.5),
    Close,
    Move(11.0, 7.5),
    Line(11.0, 4.0),
    Line(17.5, 4.0),
    Line(17.5, 7.5),
]);

pub(in crate::ui) const UNDO: Glyph = glyph(&[
    Move(7.0, 5.0),
    Line(4.0, 8.0),
    Line(7.0, 11.0),
    Move(4.0, 8.0),
    Line(12.0, 8.0),
    arc(12.0, 16.0, 4.0, true),
    Line(8.0, 16.0),
]);

pub(in crate::ui) const REDO: Glyph = glyph(&[
    Move(13.0, 5.0),
    Line(16.0, 8.0),
    Line(13.0, 11.0),
    Move(16.0, 8.0),
    Line(8.0, 8.0),
    arc(8.0, 16.0, 4.0, false),
    Line(12.0, 16.0),
]);

pub(in crate::ui) const CHEVRON_LEFT: Glyph =
    glyph(&[Move(12.5, 4.5), Line(7.0, 10.0), Line(12.5, 15.5)]);

pub(in crate::ui) const CHEVRON_RIGHT: Glyph =
    glyph(&[Move(7.5, 4.5), Line(13.0, 10.0), Line(7.5, 15.5)]);

pub(in crate::ui) const BACK: Glyph = glyph(&[
    Move(8.5, 5.0),
    Line(3.5, 10.0),
    Line(8.5, 15.0),
    Move(3.5, 10.0),
    Line(16.5, 10.0),
]);

pub(in crate::ui) const LETTERS: Glyph = glyph(&[
    Move(3.5, 15.0),
    Line(6.5, 5.0),
    Line(9.5, 15.0),
    Move(4.6, 11.5),
    Line(8.4, 11.5),
    Move(11.5, 5.0),
    Line(16.5, 5.0),
    Line(11.5, 15.0),
    Line(16.5, 15.0),
]);
