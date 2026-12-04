//! The video editor's transport glyphs, on the same 20-unit canvas as the
//! other tool glyphs: play, the two frame steps, the speaker with and without
//! its waves struck, and the scissors of Cut. Pause is the status glyph set's.

// -- Crate Imports --
use crate::render::{Glyph, GlyphStep};

use GlyphStep::{Arc, Close, Line, Move};

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph { canvas: 20.0, steps, parts: &[] }
}

/// A clockwise half arc of radius `r` to `(x, y)`.
const fn half(x: f32, y: f32, r: f32) -> GlyphStep {
    Arc { x, y, radius: r, clockwise: true, large: false }
}

/// A triangle pointing right.
pub(in crate::ui) const PLAY: Glyph = glyph(&[Move(7.5, 5.5), Line(15.0, 10.0), Line(7.5, 14.5), Close]);

/// A bar and a triangle pointing left: one frame back.
pub(in crate::ui) const STEP_BACK: Glyph =
    glyph(&[Move(5.0, 4.5), Line(5.0, 15.5), Move(15.5, 5.0), Line(8.0, 10.0), Line(15.5, 15.0), Close]);

/// A bar and a triangle pointing right: one frame forward.
pub(in crate::ui) const STEP_FORWARD: Glyph =
    glyph(&[Move(15.0, 4.5), Line(15.0, 15.5), Move(4.5, 5.0), Line(12.0, 10.0), Line(4.5, 15.0), Close]);

/// The speaker's body: a box and a cone.
const SPEAKER_BODY: [GlyphStep; 7] =
    [Move(3.0, 8.0), Line(6.5, 8.0), Line(10.0, 5.0), Line(10.0, 15.0), Line(6.5, 12.0), Line(3.0, 12.0), Close];

/// The speaker with two waves: sound is on.
pub(in crate::ui) const VOLUME: Glyph = glyph(&[
    SPEAKER_BODY[0],
    SPEAKER_BODY[1],
    SPEAKER_BODY[2],
    SPEAKER_BODY[3],
    SPEAKER_BODY[4],
    SPEAKER_BODY[5],
    SPEAKER_BODY[6],
    Move(13.0, 7.5),
    half(13.0, 12.5, 3.5),
    Move(15.0, 5.5),
    half(15.0, 14.5, 6.5),
]);

/// The speaker with a cross for its waves: muted, or no sound to mute.
pub(in crate::ui) const VOLUME_OFF: Glyph = glyph(&[
    SPEAKER_BODY[0],
    SPEAKER_BODY[1],
    SPEAKER_BODY[2],
    SPEAKER_BODY[3],
    SPEAKER_BODY[4],
    SPEAKER_BODY[5],
    SPEAKER_BODY[6],
    Move(13.5, 8.0),
    Line(17.5, 12.0),
    Move(17.5, 8.0),
    Line(13.5, 12.0),
]);

/// Two rings and the blades that cross between them.
pub(in crate::ui) const SCISSORS: Glyph = glyph(&[
    Move(4.0, 5.5),
    half(8.0, 5.5, 2.0),
    half(4.0, 5.5, 2.0),
    Move(4.0, 14.5),
    half(8.0, 14.5, 2.0),
    half(4.0, 14.5, 2.0),
    Move(7.5, 6.7),
    Line(16.5, 14.0),
    Move(7.5, 13.3),
    Line(16.5, 6.0),
]);
