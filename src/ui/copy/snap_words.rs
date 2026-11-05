//! Hexsnap's words: its bar's kinds, modes and Delay menu, the plate that
//! names what a capture would take, the hint list's lines for its overlay,
//! and what its chip says once a capture is copied, saved or neither. File
//! names and sizes are code and never pass through here.

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};

pub const SNAP_PHOTO: TextKey = TextKey::new("hexsnap.photo");
pub const SNAP_VIDEO: TextKey = TextKey::new("hexsnap.video");
pub const SNAP_REGION: TextKey = TextKey::new("hexsnap.region");
pub const SNAP_WINDOW: TextKey = TextKey::new("hexsnap.window");
pub const SNAP_SCREEN: TextKey = TextKey::new("hexsnap.screen");
pub const SNAP_ALL_SCREENS: TextKey = TextKey::new("hexsnap.all_screens");
pub const SNAP_TEXT: TextKey = TextKey::new("hexsnap.text");
pub const SNAP_DELAY: TextKey = TextKey::new("hexsnap.delay");
pub const SNAP_DELAY_SHORT: TemplateKey<1> = TemplateKey::new("hexsnap.delay_short", ["seconds"]);
pub const SNAP_NO_DELAY: TextKey = TextKey::new("hexsnap.no_delay");
pub const SNAP_DELAY_SECONDS: TemplateKey<1> = TemplateKey::new("hexsnap.delay_seconds", ["seconds"]);
pub const SNAP_AREA: TextKey = TextKey::new("hexsnap.area");
pub const SNAP_COLOUR_BOX: TextKey = TextKey::new("hexsnap.colour_box");
pub const SNAP_CONTROL: TextKey = TextKey::new("hexsnap.control");
pub const SNAP_DESKTOP: TextKey = TextKey::new("hexsnap.desktop");
pub const SNAP_DISPLAY: TemplateKey<1> = TemplateKey::new("hexsnap.display", ["number"]);
pub const SNAP_SCREENS: TemplateKey<1> = TemplateKey::new("hexsnap.screens", ["screens"]);
pub const SNAP_KIND_WINDOW: TextKey = TextKey::new("hexsnap.kind_window");
pub const SNAP_KIND_CONTROL: TextKey = TextKey::new("hexsnap.kind_control");
pub const SNAP_KIND_AREA: TextKey = TextKey::new("hexsnap.kind_area");
pub const SNAP_KIND_SCREEN: TextKey = TextKey::new("hexsnap.kind_screen");
pub const SNAP_COPIED_SAVED: TextKey = TextKey::new("hexsnap.copied_saved");
pub const SNAP_COPIED: TextKey = TextKey::new("hexsnap.copied");
pub const SNAP_SAVE_OFF: TextKey = TextKey::new("hexsnap.save_off");
pub const SNAP_NOT_SAVED: TextKey = TextKey::new("hexsnap.not_saved");
pub const SNAP_ON_CLIPBOARD: TextKey = TextKey::new("hexsnap.on_clipboard");
pub const SNAP_NOT_COPIED: TextKey = TextKey::new("hexsnap.not_copied");
pub const SNAP_CLIPBOARD_BUSY: TextKey = TextKey::new("hexsnap.clipboard_busy");
pub const SNAP_CLIPBOARD_REFUSED: TextKey = TextKey::new("hexsnap.clipboard_refused");
pub const SNAP_SAVED_TO: TemplateKey<1> = TemplateKey::new("hexsnap.saved_to", ["folder"]);
pub const SNAP_NOT_COPIED_EITHER: TextKey = TextKey::new("hexsnap.not_copied_either");
pub const SNAP_PRIVACY: TemplateKey<1> = TemplateKey::new("hexsnap.privacy", ["app"]);
pub const SNAP_FULLSCREEN: TextKey = TextKey::new("hexsnap.fullscreen");
pub const SNAP_SCREENS_CHANGED: TextKey = TextKey::new("hexsnap.screens_changed");
pub const SNAP_CAPTURING_IN: TemplateKey<1> = TemplateKey::new("hexsnap.capturing_in", ["seconds"]);
pub const SNAP_OPEN: TextKey = TextKey::new("hexsnap.open");
pub const SNAP_SHOW_IN_FOLDER: TextKey = TextKey::new("hexsnap.show_in_folder");
pub const SNAP_CHOOSE_FOLDER: TextKey = TextKey::new("hexsnap.choose_folder");
pub const SNAP_FOLDER_REFUSED: TextKey = TextKey::new("hexsnap.folder_refused");
pub const SNAP_NOT_TAKEN: TextKey = TextKey::new("hexsnap.not_taken");
pub const SNAP_UNTITLED: TextKey = TextKey::new("hexsnap.untitled");
pub const HINT_TAKE_WINDOW: TextKey = TextKey::new("hint.take_window");
pub const HINT_TAKE_CONTROL: TextKey = TextKey::new("hint.take_control");
pub const HINT_SMALLER_LARGER: TextKey = TextKey::new("hint.smaller_larger");
pub const HINT_CHANGE_LEVEL: TextKey = TextKey::new("hint.change_level");
pub const HINT_DRAW_AREA: TextKey = TextKey::new("hint.draw_area");
pub const HINT_SKIP_SNAP: TextKey = TextKey::new("hint.skip_snap");
pub const HINT_SNAP_OFF: TextKey = TextKey::new("hint.snap_off");
pub const HINT_MOVE_AREA: TextKey = TextKey::new("hint.move_area");
pub const HINT_CAPTURE: TextKey = TextKey::new("hint.capture");
pub const HINT_CAPTURE_WINDOW: TextKey = TextKey::new("hint.capture_window");
pub const HINT_CAPTURE_SCREEN: TextKey = TextKey::new("hint.capture_screen");
pub const HINT_CAPTURE_ALL_SCREENS: TextKey = TextKey::new("hint.capture_all_screens");
pub const HINT_SELECT_TEXT: TextKey = TextKey::new("hint.select_text");
