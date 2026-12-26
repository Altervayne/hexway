//! The words of Hexboard's panel: its search and filters, what a row says of
//! an item and in place of a hidden one, its buttons, the welcome, and how a
//! paste that did not go as asked ended. What was copied, an app's name and a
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
pub const BOARD_START_KEEPING: TextKey = TextKey::new("hexboard.start_keeping");
pub const BOARD_NOT_NOW: TextKey = TextKey::new("hexboard.not_now");
pub const BOARD_FIRST_COPY: TextKey = TextKey::new("hexboard.first_copy");
