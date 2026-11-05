//! The screen tools' words: Hexspan's modes and its readout's second line,
//! their bars' tips, the words of the hint list under a bar, and the lines
//! the run chip says as a session ends or will not open. Measured values and
//! picked colours are code and never pass through here; only the decimal
//! mark the readout writes follows the language.

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};

pub const SPAN_SPACING: TextKey = TextKey::new("hexspan.spacing");
pub const SPAN_LINE: TextKey = TextKey::new("hexspan.line");
pub const SPAN_BOX: TextKey = TextKey::new("hexspan.box");
pub const SPAN_ONE_SCREEN: TextKey = TextKey::new("hexspan.one_screen");
pub const SPAN_AT_SCALE: TemplateKey<2> = TemplateKey::new("hexspan.at_scale", ["value", "scale"]);
pub const SPAN_SNAP_TIP: TextKey = TextKey::new("hexspan.snap_tip");
pub const SPAN_LOUPE_TIP: TextKey = TextKey::new("hexspan.loupe_tip");
pub const SPAN_COPIED: TemplateKey<1> = TemplateKey::new("hexspan.copied", ["value"]);
pub const HEXPICK_REFRESH_TIP: TextKey = TextKey::new("hexpick.refresh_tip");
pub const HEXPICK_COPIED: TemplateKey<1> = TemplateKey::new("hexpick.copied", ["value"]);
pub const HEXPICK_PICKED: TemplateKey<1> = TemplateKey::new("hexpick.picked", ["value"]);
pub const HEXPICK_HDR: TextKey = TextKey::new("hexpick.hdr");
pub const HISTORY_NOT_SAVED: TextKey = TextKey::new("hexpick.history_not_saved");
pub const HINT_ALL_KEYS: TextKey = TextKey::new("hint.all_keys");
pub const HINT_CANCEL: TextKey = TextKey::new("hint.cancel");
pub const HINT_COPY: TextKey = TextKey::new("hint.copy");
pub const HINT_MOVE: TextKey = TextKey::new("hint.move");
pub const HINT_MOVE_SHORT: TextKey = TextKey::new("hint.move_short");
pub const HINT_MOVE_FAR: TextKey = TextKey::new("hint.move_far");
pub const HINT_MOVE_FAR_SHORT: TextKey = TextKey::new("hint.move_far_short");
pub const HINT_NEXT_MODE: TextKey = TextKey::new("hint.next_mode");
pub const HINT_MODE: TextKey = TextKey::new("hint.mode");
pub const HINT_SNAP: TextKey = TextKey::new("hint.snap");
pub const HINT_LOUPE: TextKey = TextKey::new("hint.loupe");
pub const HINT_MEASURE: TextKey = TextKey::new("hint.measure");
pub const HINT_MEASURE_BOX: TextKey = TextKey::new("hint.measure_box");
pub const HINT_PICK: TextKey = TextKey::new("hint.pick");
pub const HINT_PICK_MORE: TextKey = TextKey::new("hint.pick_more");
pub const HINT_MORE: TextKey = TextKey::new("hint.more");
pub const HINT_REFRESH: TextKey = TextKey::new("hint.refresh");
pub const TIP_CLOSE: TextKey = TextKey::new("screen_tool.tip_close");
pub const SCREENS_CHANGED: TextKey = TextKey::new("screen_tool.screens_changed");
pub const NOT_OVER_FULLSCREEN: TextKey = TextKey::new("screen_tool.not_over_fullscreen");
pub const GRAB_TOO_SLOW: TextKey = TextKey::new("screen_tool.grab_too_slow");
