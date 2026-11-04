//! The screen tools' words: Hexspan's modes and hints and its readout's
//! second line, Hexpick's hint, and the lines the run chip says as a session
//! ends or will not open. Measured values and picked colours are code and
//! never pass through here; only the decimal mark the readout writes follows
//! the language.

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};

pub const SPAN_SPACING: TextKey = TextKey::new("hexspan.spacing");
pub const SPAN_LINE: TextKey = TextKey::new("hexspan.line");
pub const SPAN_BOX: TextKey = TextKey::new("hexspan.box");
pub const SPAN_HINT_SPACING: TextKey = TextKey::new("hexspan.hint_spacing");
pub const SPAN_HINT_LINE: TextKey = TextKey::new("hexspan.hint_line");
pub const SPAN_HINT_BOX: TextKey = TextKey::new("hexspan.hint_box");
pub const SPAN_ONE_SCREEN: TextKey = TextKey::new("hexspan.one_screen");
pub const SPAN_AT_SCALE: TemplateKey<2> = TemplateKey::new("hexspan.at_scale", ["value", "scale"]);
pub const SPAN_COPIED: TemplateKey<1> = TemplateKey::new("hexspan.copied", ["value"]);
pub const HEXPICK_HINT: TextKey = TextKey::new("hexpick.hint");
pub const HEXPICK_COPIED: TemplateKey<1> = TemplateKey::new("hexpick.copied", ["value"]);
pub const HEXPICK_PICKED: TemplateKey<1> = TemplateKey::new("hexpick.picked", ["value"]);
pub const HEXPICK_HDR: TextKey = TextKey::new("hexpick.hdr");
pub const HISTORY_NOT_SAVED: TextKey = TextKey::new("hexpick.history_not_saved");
pub const SCREENS_CHANGED: TextKey = TextKey::new("screen_tool.screens_changed");
pub const NOT_OVER_FULLSCREEN: TextKey = TextKey::new("screen_tool.not_over_fullscreen");
pub const GRAB_TOO_SLOW: TextKey = TextKey::new("screen_tool.grab_too_slow");
