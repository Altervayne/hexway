//! The words of the modules history's bar panel: its header and link, the
//! lines a row says for each kind of entry and for a file that is not as it
//! was captured, the word a copied row shows, and what the empty panel says.
//! A file name, a time, a size and a colour's code are values, never words
//! here.

// -- Crate Imports --
use crate::locale::{PluralKey, TemplateKey, TextKey};

/// The panel's header, and the link in it that opens the history window.
pub const HISTORY_RECENT: TextKey = TextKey::new("history.panel.recent");
pub const HISTORY_OPEN_WINDOW: TextKey = TextKey::new("history.panel.open_history");
/// The empty panel: what it says, then how to capture. {key}: the capture
/// hotkey; without one the second line names the Print Screen key.
pub const HISTORY_NOTHING: TextKey = TextKey::new("history.panel.nothing");
pub const HISTORY_PRESS_CHORD: TemplateKey<1> = TemplateKey::new("history.panel.press_chord", ["key"]);
pub const HISTORY_PRESS_KEY: TextKey = TextKey::new("history.panel.press_key");
/// Text read from the screen: a row's first line, then the counts of its
/// second.
pub const HISTORY_TEXT_READ: TextKey = TextKey::new("history.panel.text_from_screen");
pub const HISTORY_LINES: PluralKey<0> = PluralKey::new("history.panel.lines", []);
pub const HISTORY_CHARACTERS: PluralKey<0> = PluralKey::new("history.panel.characters", []);
/// A colour's, a measure's and a clipboard-only picture's second line.
/// {mode}: the ruler's mode.
pub const HISTORY_COLOUR: TextKey = TextKey::new("history.panel.colour");
pub const HISTORY_MEASURE_MODE: TemplateKey<1> = TemplateKey::new("history.panel.measure_mode", ["mode"]);
pub const HISTORY_CLIPBOARD_ONLY: TextKey = TextKey::new("history.panel.clipboard_only");
/// A file that is not as it was captured, or out of reach.
pub const HISTORY_CHANGED: TextKey = TextKey::new("history.panel.changed");
pub const HISTORY_MISSING: TextKey = TextKey::new("history.panel.missing");
pub const HISTORY_DRIVE_ABSENT: TextKey = TextKey::new("history.panel.drive_absent");
pub const HISTORY_NETWORK: TextKey = TextKey::new("history.panel.network");
pub const HISTORY_NOT_KEPT: TextKey = TextKey::new("history.panel.not_kept");
/// A row whose entry was copied, or could not be.
pub const HISTORY_COPIED: TextKey = TextKey::new("history.panel.copied");
pub const HISTORY_NOT_COPIED: TextKey = TextKey::new("history.panel.not_copied");
/// The tips of a row's action icons.
pub const HISTORY_TIP_COPY: TextKey = TextKey::new("history.panel.tip_copy");
pub const HISTORY_TIP_COPY_FILE: TextKey = TextKey::new("history.panel.tip_copy_file");
pub const HISTORY_TIP_SHOW_FOLDER: TextKey = TextKey::new("history.panel.tip_show_folder");
pub const HISTORY_TIP_STAR: TextKey = TextKey::new("history.panel.tip_star");
pub const HISTORY_TIP_STARRED: TextKey = TextKey::new("history.panel.tip_starred");
