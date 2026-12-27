//! The words of Hexboard's panel: its search and filters, what a row says of
//! an item and in place of a hidden one, its buttons, the welcome, and how a
//! paste that did not go as asked ended, its menus, the questions before an
//! app is left out or the history cleared, and the lines under its head. What was copied, an app's name and a
//! file's are values, never words here.

// -- Crate Imports --
use crate::locale::{PluralKey, TemplateKey, TextKey};

/// The welcome's title, the action's own name.
pub const BOARD_TITLE: TextKey = TextKey::new("action.clipboard_history");
pub const BOARD_SEARCH: TextKey = TextKey::new("hexboard.search");
/// The filters, and the two groups of the list.
pub const BOARD_ALL: TextKey = TextKey::new("hexboard.all");
pub const BOARD_TEXT: TextKey = TextKey::new("hexboard.text");
pub const BOARD_LINKS: TextKey = TextKey::new("hexboard.links");
pub const BOARD_IMAGES: TextKey = TextKey::new("hexboard.images");
pub const BOARD_FILES: TextKey = TextKey::new("hexboard.files");
pub const BOARD_PINNED: TextKey = TextKey::new("hexboard.pinned");
pub const BOARD_RECENT: TextKey = TextKey::new("hexboard.recent");
/// The words that, typed alone, show one kind.
pub const BOARD_IMAGE_WORDS: TextKey = TextKey::new("hexboard.image_words");
pub const BOARD_LINK_WORDS: TextKey = TextKey::new("hexboard.link_words");
pub const BOARD_FILE_WORDS: TextKey = TextKey::new("hexboard.file_words");
/// The empty panel, and a search that finds nothing.
pub const BOARD_NOTHING: TextKey = TextKey::new("hexboard.nothing");
/// The same while copies are not kept, the line that says so, and its button.
pub const BOARD_NOTHING_OFF: TextKey = TextKey::new("hexboard.nothing_off");
pub const BOARD_OFF: TextKey = TextKey::new("hexboard.off");
pub const BOARD_TURN_ON: TextKey = TextKey::new("hexboard.turn_on");
pub const BOARD_NO_MATCH: TextKey = TextKey::new("hexboard.no_match");
pub const BOARD_LATE: TextKey = TextKey::new("hexboard.late");
/// The line of a presentation, and what the key beside it does.
pub const BOARD_PRESENTING: TextKey = TextKey::new("hexboard.presenting");
pub const BOARD_PRESENTING_KEY: TextKey = TextKey::new("hexboard.presenting_key");
/// What an item is.
pub const BOARD_KIND_TEXT: TextKey = TextKey::new("hexboard.kind_text");
pub const BOARD_KIND_LINK: TextKey = TextKey::new("hexboard.kind_link");
pub const BOARD_KIND_COLOUR: TextKey = TextKey::new("hexboard.kind_colour");
pub const BOARD_KIND_IMAGE: TextKey = TextKey::new("hexboard.kind_image");
pub const BOARD_KIND_FILE: TextKey = TextKey::new("hexboard.kind_file");
pub const BOARD_KIND_FILES: PluralKey<0> = PluralKey::new("hexboard.kind_files", []);
pub const BOARD_KIND_FILES_LEAST: TemplateKey<1> = TemplateKey::new("hexboard.kind_files_least", ["value"]);
pub const BOARD_IMAGE_SIZE: TemplateKey<2> = TemplateKey::new("hexboard.image_size", ["width", "height"]);
pub const BOARD_KIND_SIZE: TemplateKey<2> = TemplateKey::new("hexboard.kind_size", ["kind", "size"]);
pub const BOARD_MORE_FILES: TemplateKey<2> = TemplateKey::new("hexboard.more_files", ["name", "more"]);
pub const BOARD_MORE_FILES_LEAST: TemplateKey<2> = TemplateKey::new("hexboard.more_files_least", ["name", "more"]);
pub const BOARD_NO_PREVIEW: TextKey = TextKey::new("hexboard.no_preview");
/// A row's tags.
pub const BOARD_MISSING: TextKey = TextKey::new("hexboard.missing");
pub const BOARD_FORMATTED: TextKey = TextKey::new("hexboard.formatted");
/// A row's age, up to a day.
pub const BOARD_AGE_MINUTES: TemplateKey<1> = TemplateKey::new("hexboard.age_minutes", ["value"]);
pub const BOARD_AGE_HOURS: TemplateKey<1> = TemplateKey::new("hexboard.age_hours", ["value"]);
/// The preview's buttons.
pub const BOARD_PASTE: TextKey = TextKey::new("hexboard.paste");
pub const BOARD_PLAIN_TEXT: TextKey = TextKey::new("hexboard.plain_text");
/// How a paste ended that did not go as asked.
pub const BOARD_FILE_GONE: TextKey = TextKey::new("hexboard.file_gone");
pub const BOARD_COPIED: TextKey = TextKey::new("hexboard.copied");
pub const BOARD_COPIED_ADMIN: TextKey = TextKey::new("hexboard.copied_admin");
pub const BOARD_COPIED_WINDOW_GONE: TextKey = TextKey::new("hexboard.copied_window_gone");
pub const BOARD_OVERTAKEN: TextKey = TextKey::new("hexboard.overtaken");
pub const BOARD_NOT_COPIED: TextKey = TextKey::new("hexboard.not_copied");
pub const BOARD_PASTED_FILES: PluralKey<1> = PluralKey::new("hexboard.pasted_files", ["gone"]);
pub const BOARD_SKIPPED_FILES: PluralKey<0> = PluralKey::new("hexboard.skipped_files", []);
/// The first opening, and the line at the first copy kept after it.
pub const BOARD_WELCOME: TextKey = TextKey::new("hexboard.welcome");
/// The welcome's choice about Win+V.
pub const BOARD_WELCOME_WIN_V: TextKey = TextKey::new("hexboard.welcome_win_v");
pub const BOARD_START_KEEPING: TextKey = TextKey::new("hexboard.start_keeping");
pub const BOARD_NOT_NOW: TextKey = TextKey::new("hexboard.not_now");
pub const BOARD_FIRST_COPY: TextKey = TextKey::new("hexboard.first_copy");
/// What can be done with an item.
pub const BOARD_COPY: TextKey = TextKey::new("hexboard.copy");
pub const BOARD_PIN: TextKey = TextKey::new("hexboard.pin");
pub const BOARD_UNPIN: TextKey = TextKey::new("hexboard.unpin");
pub const BOARD_DELETE: TextKey = TextKey::new("hexboard.delete");
pub const BOARD_OPEN: TextKey = TextKey::new("hexboard.open");
pub const BOARD_OPEN_RUNS: TextKey = TextKey::new("hexboard.open_runs");
pub const BOARD_FOLDER: TextKey = TextKey::new("hexboard.folder");
pub const BOARD_PASTE_PLAIN: TextKey = TextKey::new("hexboard.paste_plain");
pub const BOARD_TEXT_ONLY: TextKey = TextKey::new("hexboard.text_only");
pub const BOARD_NEVER_FROM: TemplateKey<1> = TemplateKey::new("hexboard.never_from", ["app"]);
pub const BOARD_DELETED: TextKey = TextKey::new("hexboard.deleted");
pub const BOARD_UNDO: TextKey = TextKey::new("hexboard.undo");
/// The menus of the head.
pub const BOARD_CLEAR_MENU: TextKey = TextKey::new("hexboard.clear_menu");
pub const BOARD_EVERYTHING_MENU: TextKey = TextKey::new("hexboard.everything_menu");
pub const BOARD_PAUSE_HALF_HOUR: TextKey = TextKey::new("hexboard.pause_half_hour");
pub const BOARD_PAUSE_HOUR: TextKey = TextKey::new("hexboard.pause_hour");
pub const BOARD_PAUSE_ON: TextKey = TextKey::new("hexboard.pause_on");
/// What is asked before an app is left out, and what came of it.
pub const BOARD_NEVER_ASK: TemplateKey<1> = TemplateKey::new("hexboard.never_ask", ["app"]);
pub const BOARD_NEVER_REMOVE: PluralKey<0> = PluralKey::new("hexboard.never_remove", []);
pub const BOARD_NEVER: TextKey = TextKey::new("hexboard.never");
pub const BOARD_NEVER_DONE: TemplateKey<1> = TemplateKey::new("hexboard.never_done", ["app"]);
pub const BOARD_NEVER_FAILED: TextKey = TextKey::new("hexboard.never_failed");
pub const BOARD_NEVER_UNSAVED: TextKey = TextKey::new("hexboard.never_unsaved");
/// The same, when the line that names Hexboard is gone from its file.
pub const BOARD_NEVER_LOST_HEADER: TextKey = TextKey::new("hexboard.never_lost_header");
/// An answer about recording that the file does not hold, said on the status
/// line once the panel closed.
pub const BOARD_OFF_UNSAVED: TextKey = TextKey::new("hexboard.off_unsaved");
pub const BOARD_ON_UNSAVED: TextKey = TextKey::new("hexboard.on_unsaved");
pub const BOARD_OFF_LOST_HEADER: TextKey = TextKey::new("hexboard.off_lost_header");
pub const BOARD_ON_LOST_HEADER: TextKey = TextKey::new("hexboard.on_lost_header");
/// What is asked before the history is cleared, and what came of it.
pub const BOARD_CLEAR_ASK: TextKey = TextKey::new("hexboard.clear_ask");
pub const BOARD_CLEAR_ASK_ALL: TextKey = TextKey::new("hexboard.clear_ask_all");
pub const BOARD_CLEAR_PINS: TextKey = TextKey::new("hexboard.clear_pins");
pub const BOARD_CLEAR: TextKey = TextKey::new("hexboard.clear");
pub const BOARD_CLEARED: TextKey = TextKey::new("hexboard.cleared");
pub const BOARD_CLEARED_LEFT: TextKey = TextKey::new("hexboard.cleared_left");
pub const BOARD_NOT_CLEARED: TextKey = TextKey::new("hexboard.not_cleared");
pub const BOARD_LEFT_ITEMS: TextKey = TextKey::new("hexboard.left_items");
pub const BOARD_LEFT_LIST: TextKey = TextKey::new("hexboard.left_list");
pub const BOARD_LEFT_LIST_AND_KEY: TextKey = TextKey::new("hexboard.left_list_and_key");
pub const BOARD_LEFT_KEY: TextKey = TextKey::new("hexboard.left_key");
pub const BOARD_ANSWER_FIRST: TextKey = TextKey::new("hexboard.answer_first");
pub const BOARD_EVERYTHING_ASK: TextKey = TextKey::new("hexboard.everything_ask");
pub const BOARD_EVERYTHING_WHAT: TextKey = TextKey::new("hexboard.everything_what");
pub const BOARD_EVERYTHING: TextKey = TextKey::new("hexboard.everything");
/// The lines under the head, and their buttons.
pub const BOARD_PAUSED_UNTIL: TemplateKey<1> = TemplateKey::new("hexboard.paused_until", ["time"]);
pub const BOARD_PAUSED: TextKey = TextKey::new("hexboard.paused");
pub const BOARD_RESUME: TextKey = TextKey::new("hexboard.resume");
pub const BOARD_WITHHELD: TextKey = TextKey::new("hexboard.withheld");
pub const BOARD_TOO_LARGE: TemplateKey<1> = TemplateKey::new("hexboard.too_large", ["size"]);
pub const BOARD_IN_USE: TextKey = TextKey::new("hexboard.in_use");
pub const BOARD_SETUP_UNFINISHED: TextKey = TextKey::new("hexboard.setup_unfinished");
pub const BOARD_UNSAVED: TextKey = TextKey::new("hexboard.unsaved");
pub const BOARD_KEY_LOST: TextKey = TextKey::new("hexboard.key_lost");
pub const BOARD_REBUILT: TextKey = TextKey::new("hexboard.rebuilt");
pub const BOARD_TOLD: TextKey = TextKey::new("hexboard.told");
pub const BOARD_HELD: PluralKey<0> = PluralKey::new("hexboard.held", []);
pub const BOARD_HELD_REMOVE: TemplateKey<1> = TemplateKey::new("hexboard.held_remove", ["value"]);
pub const BOARD_HELD_KEEP: TextKey = TextKey::new("hexboard.held_keep");
/// The settings' steps the panel makes.
pub const BOARD_KEEP_LIMITS: TextKey = TextKey::new("hexboard.keep_limits");
pub const BOARD_HIDE_PREVIEWS: TextKey = TextKey::new("hexboard.hide_previews");
/// The pins hold as many as they may.
pub const BOARD_PIN_FULL: TextKey = TextKey::new("hexboard.pin_full");
