//! The Hexsnap editor's words: its title bar's name, Undo and Redo, what the
//! property strip and its Done button say, and the size shown in pixels.

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};

/// The title bar: the product's name and the still's size.
pub const EDITOR_CAPTION: TemplateKey<2> = TemplateKey::new("hexsnap.editor_caption", ["width", "height"]);
pub const EDITOR_UNDO: TextKey = TextKey::new("hexsnap.editor_undo");
pub const EDITOR_REDO: TextKey = TextKey::new("hexsnap.editor_redo");
pub const EDITOR_LINE: TextKey = TextKey::new("hexsnap.editor_line");
pub const EDITOR_PLATE: TextKey = TextKey::new("hexsnap.editor_plate");
pub const EDITOR_SOLID: TextKey = TextKey::new("hexsnap.editor_solid");
pub const EDITOR_MOSAIC: TextKey = TextKey::new("hexsnap.editor_mosaic");
pub const EDITOR_NOT_SECURE: TextKey = TextKey::new("hexsnap.editor_not_secure");
pub const EDITOR_APPLY: TextKey = TextKey::new("hexsnap.editor_apply");
pub const EDITOR_CANCEL: TextKey = TextKey::new("hexsnap.editor_cancel");
pub const EDITOR_COPY: TextKey = TextKey::new("hexsnap.editor_copy");
pub const EDITOR_SAVE_AS: TextKey = TextKey::new("hexsnap.editor_save_as");
pub const EDITOR_DONE: TextKey = TextKey::new("hexsnap.editor_done");
pub const EDITOR_REPLACE: TextKey = TextKey::new("hexsnap.editor_replace");
pub const EDITOR_REPLACE_HINT: TextKey = TextKey::new("hexsnap.editor_replace_hint");
pub const EDITOR_KEEP_BOTH: TextKey = TextKey::new("hexsnap.editor_keep_both");
pub const EDITOR_KEEP_BOTH_HINT: TextKey = TextKey::new("hexsnap.editor_keep_both_hint");
/// The letter the Text tool's three size cells draw at three sizes.
pub const EDITOR_TEXT_SAMPLE: TextKey = TextKey::new("hexsnap.editor_text_sample");
pub const EDITOR_FIT: TextKey = TextKey::new("hexsnap.editor_fit");
/// A size in pixels: the title bar's, the status bar's and the crop's.
pub const EDITOR_SIZE: TemplateKey<2> = TemplateKey::new("hexsnap.editor_size", ["width", "height"]);
