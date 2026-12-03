//! The Hexsnap editor's words: its title bar's name, Undo and Redo, what the
//! property strip and its Done button say, and the size shown in pixels.

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};

/// The title bar: the product's name and the still's size.
pub const EDITOR_CAPTION: TemplateKey<2> = TemplateKey::new("hexsnap.editor_caption", ["width", "height"]);
pub const EDITOR_UNDO: TextKey = TextKey::new("hexsnap.editor_undo");
pub const EDITOR_REDO: TextKey = TextKey::new("hexsnap.editor_redo");
/// Undo and Redo once there is a step to walk: the step is named after the colon.
pub const EDITOR_UNDO_STEP: TemplateKey<1> = TemplateKey::new("hexsnap.editor_undo_step", ["step"]);
pub const EDITOR_REDO_STEP: TemplateKey<1> = TemplateKey::new("hexsnap.editor_redo_step", ["step"]);
/// What a step is called: a mark added by each tool, and each edit of a mark.
pub const EDITOR_EDIT_PEN: TextKey = TextKey::new("hexsnap.editor_edit_pen");
pub const EDITOR_EDIT_HIGHLIGHTER: TextKey = TextKey::new("hexsnap.editor_edit_highlighter");
pub const EDITOR_EDIT_ARROW: TextKey = TextKey::new("hexsnap.editor_edit_arrow");
pub const EDITOR_EDIT_RECTANGLE: TextKey = TextKey::new("hexsnap.editor_edit_rectangle");
pub const EDITOR_EDIT_ELLIPSE: TextKey = TextKey::new("hexsnap.editor_edit_ellipse");
pub const EDITOR_EDIT_TEXT: TextKey = TextKey::new("hexsnap.editor_edit_text");
pub const EDITOR_EDIT_STEP: TextKey = TextKey::new("hexsnap.editor_edit_step");
pub const EDITOR_EDIT_HIDE: TextKey = TextKey::new("hexsnap.editor_edit_hide");
pub const EDITOR_EDIT_MOVE: TextKey = TextKey::new("hexsnap.editor_edit_move");
pub const EDITOR_EDIT_RESIZE: TextKey = TextKey::new("hexsnap.editor_edit_resize");
pub const EDITOR_EDIT_STYLE: TextKey = TextKey::new("hexsnap.editor_edit_style");
pub const EDITOR_EDIT_TEXT_EDIT: TextKey = TextKey::new("hexsnap.editor_edit_text_edit");
pub const EDITOR_EDIT_DELETE: TextKey = TextKey::new("hexsnap.editor_edit_delete");
pub const EDITOR_EDIT_CROP: TextKey = TextKey::new("hexsnap.editor_edit_crop");
pub const EDITOR_EDIT_CUT: TextKey = TextKey::new("hexsnap.editor_edit_cut");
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
/// The band asking before an edited capture closes: its question with saving
/// on and off, and its Save and Discard buttons.
pub const EDITOR_CLOSE_SAVE_ASK: TextKey = TextKey::new("hexsnap.editor_close_save_ask");
pub const EDITOR_CLOSE_COPY_ASK: TextKey = TextKey::new("hexsnap.editor_close_copy_ask");
pub const EDITOR_CLOSE_SAVE: TextKey = TextKey::new("hexsnap.editor_close_save");
pub const EDITOR_CLOSE_DISCARD: TextKey = TextKey::new("hexsnap.editor_close_discard");
/// The letter the Text tool's three size cells draw at three sizes.
pub const EDITOR_TEXT_SAMPLE: TextKey = TextKey::new("hexsnap.editor_text_sample");
/// The hint in an empty text box on the canvas.
pub const EDITOR_TYPE_TEXT: TextKey = TextKey::new("hexsnap.editor_type_text");
pub const EDITOR_FIT: TextKey = TextKey::new("hexsnap.editor_fit");
/// The note under the zoom menu: what 100 percent means.
pub const EDITOR_ZOOM_NOTE: TextKey = TextKey::new("hexsnap.editor_zoom_note");
/// Done's tip when the capture went to no file: it updates the clipboard.
pub const EDITOR_DONE_CLIPBOARD: TextKey = TextKey::new("hexsnap.editor_done_clipboard");
/// The tool rail's tips: each tool's name, and the line under three of them.
pub const EDITOR_TOOL_SELECT: TextKey = TextKey::new("hexsnap.editor_tool_select");
pub const EDITOR_TOOL_PEN: TextKey = TextKey::new("hexsnap.editor_tool_pen");
pub const EDITOR_TOOL_HIGHLIGHTER: TextKey = TextKey::new("hexsnap.editor_tool_highlighter");
pub const EDITOR_TOOL_ARROW: TextKey = TextKey::new("hexsnap.editor_tool_arrow");
pub const EDITOR_TOOL_RECTANGLE: TextKey = TextKey::new("hexsnap.editor_tool_rectangle");
pub const EDITOR_TOOL_ELLIPSE: TextKey = TextKey::new("hexsnap.editor_tool_ellipse");
pub const EDITOR_TOOL_TEXT: TextKey = TextKey::new("hexsnap.editor_tool_text");
pub const EDITOR_TOOL_STEP: TextKey = TextKey::new("hexsnap.editor_tool_step");
pub const EDITOR_TOOL_HIDE: TextKey = TextKey::new("hexsnap.editor_tool_hide");
pub const EDITOR_TOOL_CROP: TextKey = TextKey::new("hexsnap.editor_tool_crop");
pub const EDITOR_TIP_SELECT: TextKey = TextKey::new("hexsnap.editor_tip_select");
pub const EDITOR_TIP_HIDE: TextKey = TextKey::new("hexsnap.editor_tip_hide");
pub const EDITOR_TIP_CROP: TextKey = TextKey::new("hexsnap.editor_tip_crop");
/// The status bar's line when a drag made no mark: the marks or the steps are at their most.
pub const EDITOR_NO_MORE_MARKS: TextKey = TextKey::new("hexsnap.editor_no_more_marks");
pub const EDITOR_NO_MORE_STEPS: TextKey = TextKey::new("hexsnap.editor_no_more_steps");
/// The one-time line the first editor says on its status bar, naming the setting.
pub const EDITOR_INTRODUCED: TextKey = TextKey::new("hexsnap.editor_introduced");
/// A size in pixels: the title bar's, the status bar's and the crop's.
pub const EDITOR_SIZE: TemplateKey<2> = TemplateKey::new("hexsnap.editor_size", ["width", "height"]);
/// The custom ink's popup: Pick from screen, the HEX field's refusal, and the
/// status bar's line when the pick cannot open.
pub const EDITOR_PICK_FROM_SCREEN: TextKey = TextKey::new("hexsnap.editor_pick_from_screen");
pub const EDITOR_HEX_INVALID: TextKey = TextKey::new("hexsnap.editor_hex_invalid");
pub const EDITOR_PICK_REFUSED: TextKey = TextKey::new("hexsnap.editor_pick_refused");
