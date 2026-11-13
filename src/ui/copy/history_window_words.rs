//! The words of the modules history window: its caption, the search box's
//! hint, the rail's filters, the sorts, the day groups, what an empty list
//! says, the line under a list that was cut at its count, the view toggle's
//! tips, the strip over a selection, and the detail sheet's lines. The words
//! of a row are the panel's (`history_words`).

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};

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
/// A size under a megabyte, in whole kilobytes (a started kilobyte counts).
/// {value}: the number.
pub const HISTORY_SIZE_KILOBYTES: TemplateKey<1> = TemplateKey::new("history.window.size_kilobytes", ["value"]);
/// Under the preview of text read from the screen when none was kept.
pub const HISTORY_TEXT_NOT_KEPT: TextKey = TextKey::new("history.window.text_not_kept");
