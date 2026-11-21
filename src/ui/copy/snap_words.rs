//! Hexsnap's words: its bar's kinds, modes and Delay menu, the plate that
//! names what a capture would take (with the roles of the controls UI
//! Automation finds), the hint list's lines for its overlay, and what its
//! chip says once a capture is copied, saved or neither, or once its text
//! is read. File names and sizes are code and never pass through here.

// -- Crate Imports --
use crate::locale::{PluralKey, TemplateKey, TextKey};

/// The word a screenshot's file name starts with, before its date and time.
pub const SNAP_FILE_SCREENSHOT: TextKey = TextKey::new("snap_file.screenshot");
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
pub const SNAP_DESKTOP: TextKey = TextKey::new("hexsnap.desktop");
pub const SNAP_DISPLAY: TemplateKey<1> = TemplateKey::new("hexsnap.display", ["number"]);
pub const SNAP_SCREENS: TemplateKey<1> = TemplateKey::new("hexsnap.screens", ["screens"]);
pub const SNAP_KIND_WINDOW: TextKey = TextKey::new("hexsnap.kind_window");
pub const SNAP_KIND_CONTROL: TextKey = TextKey::new("hexsnap.kind_control");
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
/// The chip's action that opens the capture in the editor, and the two
/// lines that lead a chip whose capture cannot be edited.
pub const SNAP_EDIT: TextKey = TextKey::new("hexsnap.edit");
/// The chip's line when an Edit could not open an editor.
pub const SNAP_NOT_EDITED: TextKey = TextKey::new("hexsnap.not_edited");
pub const SNAP_TOO_LARGE: TextKey = TextKey::new("hexsnap.too_large");
pub const SNAP_TOO_MANY: TextKey = TextKey::new("hexsnap.too_many");
pub const SNAP_SHOW_IN_FOLDER: TextKey = TextKey::new("hexsnap.show_in_folder");
pub const SNAP_CHOOSE_FOLDER: TextKey = TextKey::new("hexsnap.choose_folder");
pub const SNAP_FOLDER_REFUSED: TextKey = TextKey::new("hexsnap.folder_refused");
pub const SNAP_NOT_TAKEN: TextKey = TextKey::new("hexsnap.not_taken");
pub const SNAP_UNTITLED: TextKey = TextKey::new("hexsnap.untitled");
/// The Hexsnap editor's window name.
pub const SNAP_EDITOR_TITLE: TextKey = TextKey::new("hexsnap.editor_title");
pub const SNAP_TEXT_COPIED: PluralKey<0> = PluralKey::new("hexsnap.text_copied", []);
pub const SNAP_NO_TEXT: TextKey = TextKey::new("hexsnap.no_text");
pub const SNAP_NO_TEXT_LANGUAGE: TextKey = TextKey::new("hexsnap.no_text_language");
pub const SNAP_LANGUAGE_SETTINGS: TextKey = TextKey::new("hexsnap.language_settings");
pub const SNAP_TEXT_NOT_READ: TextKey = TextKey::new("hexsnap.text_not_read");
pub const SNAP_TEXT_NOT_COPIED: TextKey = TextKey::new("hexsnap.text_not_copied");
pub const SNAP_TEXT_REFUSED: TextKey = TextKey::new("hexsnap.text_refused");
pub const SNAP_CLIPBOARD_CHANGED: TextKey = TextKey::new("hexsnap.clipboard_changed");
pub const SNAP_COPY_TEXT: TextKey = TextKey::new("hexsnap.copy_text");
pub const SNAP_ROLE_BUTTON: TextKey = TextKey::new("hexsnap.role.button");
pub const SNAP_ROLE_LINK: TextKey = TextKey::new("hexsnap.role.link");
pub const SNAP_ROLE_TEXT_FIELD: TextKey = TextKey::new("hexsnap.role.text_field");
pub const SNAP_ROLE_TEXT: TextKey = TextKey::new("hexsnap.role.text");
pub const SNAP_ROLE_DOCUMENT: TextKey = TextKey::new("hexsnap.role.document");
pub const SNAP_ROLE_LIST: TextKey = TextKey::new("hexsnap.role.list");
pub const SNAP_ROLE_LIST_ITEM: TextKey = TextKey::new("hexsnap.role.list_item");
pub const SNAP_ROLE_MENU: TextKey = TextKey::new("hexsnap.role.menu");
pub const SNAP_ROLE_MENU_ITEM: TextKey = TextKey::new("hexsnap.role.menu_item");
pub const SNAP_ROLE_TABS: TextKey = TextKey::new("hexsnap.role.tabs");
pub const SNAP_ROLE_TAB: TextKey = TextKey::new("hexsnap.role.tab");
pub const SNAP_ROLE_CHECK_BOX: TextKey = TextKey::new("hexsnap.role.check_box");
pub const SNAP_ROLE_RADIO_BUTTON: TextKey = TextKey::new("hexsnap.role.radio_button");
pub const SNAP_ROLE_COMBO_BOX: TextKey = TextKey::new("hexsnap.role.combo_box");
pub const SNAP_ROLE_TREE_ITEM: TextKey = TextKey::new("hexsnap.role.tree_item");
pub const SNAP_ROLE_IMAGE: TextKey = TextKey::new("hexsnap.role.image");
pub const SNAP_ROLE_TOOLBAR: TextKey = TextKey::new("hexsnap.role.toolbar");
pub const SNAP_ROLE_PANEL: TextKey = TextKey::new("hexsnap.role.panel");
pub const SNAP_ROLE_GROUP: TextKey = TextKey::new("hexsnap.role.group");
pub const SNAP_ROLE_HEADER: TextKey = TextKey::new("hexsnap.role.header");
pub const SNAP_ROLE_SLIDER: TextKey = TextKey::new("hexsnap.role.slider");
pub const SNAP_ROLE_SCROLL_BAR: TextKey = TextKey::new("hexsnap.role.scroll_bar");
pub const SNAP_ROLE_TABLE: TextKey = TextKey::new("hexsnap.role.table");
pub const SNAP_ROLE_ITEM: TextKey = TextKey::new("hexsnap.role.item");
pub const HINT_LARGER: TextKey = TextKey::new("hint.larger");
pub const HINT_SMALLER: TextKey = TextKey::new("hint.smaller");
pub const HINT_DRAW: TextKey = TextKey::new("hint.draw");
pub const HINT_SKIP_SNAP: TextKey = TextKey::new("hint.skip_snap");
pub const HINT_SNAP_OFF: TextKey = TextKey::new("hint.snap_off");
pub const HINT_MOVE_AREA: TextKey = TextKey::new("hint.move_area");
pub const HINT_CAPTURE: TextKey = TextKey::new("hint.capture");
pub const HINT_CAPTURE_WINDOW: TextKey = TextKey::new("hint.capture_window");
pub const HINT_CAPTURE_SCREEN: TextKey = TextKey::new("hint.capture_screen");
pub const HINT_CAPTURE_ALL_SCREENS: TextKey = TextKey::new("hint.capture_all_screens");
pub const HINT_SELECT_TEXT: TextKey = TextKey::new("hint.select_text");
pub const HINT_SELECT: TextKey = TextKey::new("hint.select");
pub const HINT_READ_TEXT: TextKey = TextKey::new("hint.read_text");
