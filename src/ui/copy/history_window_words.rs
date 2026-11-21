//! The words of the modules history window: its caption, the search box's
//! hint, the rail's filters, the sorts, the day groups, what an empty list
//! says, the line under a list that was cut at its count, the view toggle's
//! tips, the strip over a selection, the detail sheet's lines, and what
//! removes, deletes and clears say and ask. The words of a row are the
//! panel's (`history_words`).

// -- Crate Imports --
use crate::locale::{PluralKey, TemplateKey, TextKey};

/// The window's caption, and its button on the bar.
pub const MODULES_HISTORY_TITLE: TextKey = TextKey::new("history.window.title");
/// The search box's hint.
pub const HISTORY_SEARCH: TextKey = TextKey::new("history.window.search");
/// The rail's filters; Favourites sits under Colours.
pub const HISTORY_FILTER_ALL: TextKey = TextKey::new("history.window.filter_all");
pub const HISTORY_FILTER_SCREENSHOTS: TextKey = TextKey::new("history.window.filter_screenshots");
pub const HISTORY_FILTER_RECORDINGS: TextKey = TextKey::new("history.window.filter_recordings");
pub const HISTORY_FILTER_TEXT: TextKey = TextKey::new("history.window.filter_text");
pub const HISTORY_FILTER_COLOURS: TextKey = TextKey::new("history.window.filter_colours");
pub const HISTORY_FILTER_FAVOURITES: TextKey = TextKey::new("history.window.filter_favourites");
pub const HISTORY_FILTER_MEASURES: TextKey = TextKey::new("history.window.filter_measures");
/// The sorts, as the strip's link names the one the list is in.
pub const HISTORY_SORT_NEWEST: TextKey = TextKey::new("history.window.sort_newest");
pub const HISTORY_SORT_OLDEST: TextKey = TextKey::new("history.window.sort_oldest");
pub const HISTORY_SORT_NAME: TextKey = TextKey::new("history.window.sort_name");
pub const HISTORY_SORT_SIZE: TextKey = TextKey::new("history.window.sort_size");
/// The day groups of a list sorted by time.
pub const HISTORY_DAY_TODAY: TextKey = TextKey::new("history.window.day_today");
pub const HISTORY_DAY_YESTERDAY: TextKey = TextKey::new("history.window.day_yesterday");
pub const HISTORY_DAY_WEEK: TextKey = TextKey::new("history.window.day_week");
pub const HISTORY_DAY_EARLIER: TextKey = TextKey::new("history.window.day_earlier");
/// A search that finds nothing, and the button that ends it. {query}: what
/// was typed.
pub const HISTORY_NO_MATCH: TemplateKey<1> = TemplateKey::new("history.window.no_match", ["query"]);
pub const HISTORY_CLEAR_SEARCH: TextKey = TextKey::new("history.window.clear_search");
/// A filter that holds nothing, and the button that leaves it.
pub const HISTORY_NONE_SCREENSHOTS: TextKey = TextKey::new("history.window.none_screenshots");
pub const HISTORY_NONE_RECORDINGS: TextKey = TextKey::new("history.window.none_recordings");
pub const HISTORY_NONE_TEXT: TextKey = TextKey::new("history.window.none_text");
pub const HISTORY_NONE_COLOURS: TextKey = TextKey::new("history.window.none_colours");
pub const HISTORY_NONE_FAVOURITES: TextKey = TextKey::new("history.window.none_favourites");
pub const HISTORY_NONE_MEASURES: TextKey = TextKey::new("history.window.none_measures");
pub const HISTORY_SHOW_ALL: TextKey = TextKey::new("history.window.show_all");
/// Under a list whose oldest entries were let go. {limit}: how many the
/// history keeps.
pub const HISTORY_LATEST: TemplateKey<1> = TemplateKey::new("history.window.latest", ["limit"]);
/// The tips of the strip's two views.
pub const HISTORY_VIEW_GRID: TextKey = TextKey::new("history.window.view_grid");
pub const HISTORY_VIEW_LIST: TextKey = TextKey::new("history.window.view_list");
/// The strip over a selection of two or more, and its link that ends it.
/// {number}: how many are selected.
pub const HISTORY_SELECTED: TemplateKey<1> = TemplateKey::new("history.window.selected", ["number"]);
pub const HISTORY_SELECT_NONE: TextKey = TextKey::new("history.window.select_none");
/// The act that opens an entry's file, in the detail sheet and the context
/// menu.
pub const HISTORY_OPEN: TextKey = TextKey::new("history.window.open");
/// The act that opens a still in the editor, which leads for a screenshot.
pub const HISTORY_EDIT: TextKey = TextKey::new("history.window.edit");
/// The sheet's line holding when the still was last edited, and the word that
/// leads the row of an edited one.
pub const HISTORY_FACT_EDITED: TextKey = TextKey::new("history.window.fact_edited");
/// What kind of entry the detail sheet says it is: its first line.
pub const HISTORY_KIND_SCREENSHOT: TextKey = TextKey::new("history.window.kind_screenshot");
pub const HISTORY_KIND_RECORDING: TextKey = TextKey::new("history.window.kind_recording");
/// The labels of the detail sheet's lines.
pub const HISTORY_FACT_TYPE: TextKey = TextKey::new("history.window.fact_type");
pub const HISTORY_FACT_DATE: TextKey = TextKey::new("history.window.fact_date");
pub const HISTORY_FACT_PIXELS: TextKey = TextKey::new("history.window.fact_pixels");
pub const HISTORY_FACT_LENGTH: TextKey = TextKey::new("history.window.fact_length");
pub const HISTORY_FACT_SIZE: TextKey = TextKey::new("history.window.fact_size");
pub const HISTORY_FACT_LOCATION: TextKey = TextKey::new("history.window.fact_location");
pub const HISTORY_FACT_MODE: TextKey = TextKey::new("history.window.fact_mode");
pub const HISTORY_FACT_LINES: TextKey = TextKey::new("history.window.fact_lines");
pub const HISTORY_FACT_CHARACTERS: TextKey = TextKey::new("history.window.fact_characters");
/// The sheet's line on read text, and its value when the full text is kept.
pub const HISTORY_FACT_TEXT: TextKey = TextKey::new("history.window.fact_text");
pub const HISTORY_TEXT_KEPT: TextKey = TextKey::new("history.window.text_kept");
/// A size under a megabyte, in whole kilobytes (a started kilobyte counts).
/// {value}: the number.
pub const HISTORY_SIZE_KILOBYTES: TemplateKey<1> = TemplateKey::new("history.window.size_kilobytes", ["value"]);
/// Under the preview of text read from the screen when none was kept.
pub const HISTORY_TEXT_NOT_KEPT: TextKey = TextKey::new("history.window.text_not_kept");
/// The same, when the text was past the size the history keeps.
pub const HISTORY_TEXT_TOO_LONG: TextKey = TextKey::new("history.window.text_too_long");
/// The sheet's and the menu's removal, and the selection strip's.
pub const HISTORY_REMOVE_FROM_HISTORY: TextKey = TextKey::new("history.window.remove_from_history");
pub const HISTORY_REMOVE: TextKey = TextKey::new("history.window.remove");
/// The sheet's and the menu's delete, and the selection strip's.
pub const HISTORY_DELETE_FILE: TextKey = TextKey::new("history.window.delete_file");
pub const HISTORY_DELETE_FILES: TextKey = TextKey::new("history.window.delete_files");
/// The confirm of a delete: its question for one file, for several, and
/// its button that acts.
pub const HISTORY_RECYCLE_QUESTION: TextKey = TextKey::new("history.window.recycle_question");
pub const HISTORY_RECYCLE_MANY: PluralKey<0> = PluralKey::new("history.window.recycle_many", []);
pub const HISTORY_RECYCLE_GO: TextKey = TextKey::new("history.window.recycle_go");
/// The rail's links. {number}: how many entries' files are missing.
pub const HISTORY_REMOVE_MISSING: TemplateKey<1> = TemplateKey::new("history.window.remove_missing", ["number"]);
pub const HISTORY_CLEAR_HISTORY: TextKey = TextKey::new("history.window.clear_history");
/// The confirm of a Clear, counting the entries, with the clipboard-only
/// images among them when there are any; and its button that acts.
pub const HISTORY_CLEAR_QUESTION: PluralKey<0> = PluralKey::new("history.window.clear_question", []);
pub const HISTORY_CLEAR_QUESTION_IMAGES: PluralKey<1> = PluralKey::new("history.window.clear_question_images", ["images"]);
/// The same while a search is typed: it counts the results it clears.
pub const HISTORY_CLEAR_RESULTS: PluralKey<0> = PluralKey::new("history.window.clear_results", []);
pub const HISTORY_CLEAR_RESULTS_IMAGES: PluralKey<1> = PluralKey::new("history.window.clear_results_images", ["images"]);
pub const HISTORY_CLEAR_IMAGES: PluralKey<0> = PluralKey::new("history.window.clear_images", []);
pub const HISTORY_CLEAR_GO: TextKey = TextKey::new("history.window.clear_go");
/// A confirm's button that backs out.
pub const HISTORY_CONFIRM_CANCEL: TextKey = TextKey::new("common.cancel");
/// The toast of a removal, and its Undo.
pub const HISTORY_REMOVED: PluralKey<0> = PluralKey::new("history.window.removed", []);
pub const HISTORY_TOAST_UNDO: TextKey = TextKey::new("common.undo");
/// The notices of what went to the Recycle Bin, and of what was kept.
pub const HISTORY_RECYCLED: PluralKey<0> = PluralKey::new("history.window.recycled", []);
pub const HISTORY_NOT_DELETED: PluralKey<0> = PluralKey::new("history.window.not_deleted", []);
pub const HISTORY_NOT_REMOVED: TextKey = TextKey::new("history.window.not_removed");
