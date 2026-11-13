//! The words of the modules history window: its caption, the search box's
//! hint, the rail's filters, the sorts, the day groups, what an empty list
//! says, and the line under a list that was cut at its count. The words of a
//! row are the panel's (`history_words`).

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
