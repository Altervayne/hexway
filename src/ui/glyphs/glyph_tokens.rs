//! Hexway's glyphs by the token a record names them with
//! (`icon = glyph:sequence`), in the order the picker shows them.

// -- Crate Imports --
use super::{glyph_edit, glyph_set};
use crate::render::Glyph;

/// Every glyph a tile may take, by token.
pub(in crate::ui) const GLYPH_TOKENS: [(&str, &Glyph); 25] = [
    ("sequence", &glyph_set::SEQUENCE),
    ("folder", &glyph_edit::FOLDER),
    ("globe", &glyph_set::GLOBE),
    ("prompt", &glyph_set::PROMPT),
    ("page", &glyph_set::PAGE),
    ("bolt", &glyph_set::BOLT),
    ("search", &glyph_set::SEARCH),
    ("settings", &glyph_set::SETTINGS),
    ("nut", &glyph_set::HEXWAY_SETTINGS),
    ("lock", &glyph_set::LOCK),
    ("desktop", &glyph_set::DESKTOP),
    ("apps", &glyph_set::APPS),
    ("snip", &glyph_set::CAPTURE),
    ("pin", &glyph_edit::PIN),
    ("pencil", &glyph_edit::PENCIL),
    ("person", &glyph_set::PERSON),
    ("power", &glyph_set::POWER),
    ("restart", &glyph_set::RESTART),
    ("sign_out", &glyph_set::SIGN_OUT),
    ("external", &glyph_edit::EXTERNAL),
    ("check", &glyph_edit::CHECK),
    ("plus", &glyph_edit::PLUS),
    ("more", &glyph_edit::MORE),
    ("undo", &glyph_edit::UNDO),
    ("letters", &glyph_edit::LETTERS),
];

/// The glyph a token names.
pub(in crate::ui) fn glyph_for_token(token: &str) -> Option<&'static Glyph> {
    GLYPH_TOKENS
        .iter()
        .find(|(name, _)| token.eq_ignore_ascii_case(name))
        .map(|(_, glyph)| *glyph)
}
