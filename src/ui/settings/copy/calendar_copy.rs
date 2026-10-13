//! The words of the Calendar page and of the Bar page's "On the bar": the
//! calendar files with their states and buttons, the next event on the bar,
//! the world clocks and the field that adds one, the order of the bar's end,
//! and the steps each change makes.

// -- Crate Imports --
use super::row_copy::{GROUP_RESET, RESET_PAGE_HELP, RowCopy, copy};
use crate::locale::{PluralKey, TemplateKey, TextKey};

pub const PAGE_CALENDAR: TextKey = TextKey::new("settings.page.calendar");

const GROUP_CALENDAR_FILES: TextKey = TextKey::new("settings.group.calendar_files");
const GROUP_WORLD_CLOCKS: TextKey = TextKey::new("settings.group.world_clocks");
const GROUP_ON_THE_BAR: TextKey = TextKey::new("settings.group.on_the_bar");
const GROUP_CALENDAR: TextKey = TextKey::new("settings.group.calendar");
const GROUP_CALENDAR_BACK: TextKey = TextKey::new("settings.group.calendar_back");

pub const CALENDAR_PAGE: RowCopy = copy(
    GROUP_CALENDAR,
    TextKey::new("settings.row.calendar_page.label"),
    TextKey::new("settings.row.calendar_page.help"),
    TextKey::new("settings.row.calendar_page.keywords"),
);
pub const CALENDAR_PAGE_BUTTON: TextKey = TextKey::new("settings.button.calendar_page");
pub const CALENDAR_BACK: RowCopy = copy(
    GROUP_CALENDAR_BACK,
    TextKey::new("settings.row.calendar_back.label"),
    TextKey::new("settings.row.calendar_back.help"),
    TextKey::new("settings.row.calendar_back.keywords"),
);

pub const CALENDAR_FILES: RowCopy = copy(
    GROUP_CALENDAR_FILES,
    TextKey::new("settings.row.calendar_files.label"),
    TextKey::new("settings.row.calendar_files.help"),
    TextKey::new("settings.row.calendar_files.keywords"),
);
pub const AGENDA: RowCopy = copy(
    GROUP_CALENDAR_FILES,
    TextKey::new("settings.row.agenda.label"),
    TextKey::new("settings.row.agenda.help"),
    TextKey::new("settings.row.agenda.keywords"),
)
.with_step(TextKey::new("settings.row.agenda.step"));
pub const NEXT_EVENT: RowCopy = copy(
    GROUP_CALENDAR_FILES,
    TextKey::new("settings.row.next_event.label"),
    TextKey::new("settings.row.next_event.help"),
    TextKey::new("settings.row.next_event.keywords"),
)
.with_step(TextKey::new("settings.row.next_event.step"));
pub const WORLD_CLOCKS: RowCopy = copy(
    GROUP_WORLD_CLOCKS,
    TextKey::new("settings.row.world_clocks.label"),
    TextKey::new("settings.row.world_clocks.help"),
    TextKey::new("settings.row.world_clocks.keywords"),
);
pub const WORLD_PLACE: RowCopy = copy(
    GROUP_WORLD_CLOCKS,
    TextKey::new("settings.row.world_place.label"),
    TextKey::new("settings.row.world_place.help"),
    TextKey::new("settings.row.world_place.keywords"),
);
pub const WORLD_CITIES: RowCopy = copy(
    GROUP_WORLD_CLOCKS,
    TextKey::new("settings.row.world_cities.label"),
    TextKey::new("settings.row.world_cities.help"),
    TextKey::new("settings.row.world_cities.keywords"),
);
/// The cities when what the field holds names none.
pub const WORLD_NO_CITY: TextKey = TextKey::new("settings.row.world_cities.none");
pub const RESET_CALENDAR: RowCopy = copy(
    GROUP_RESET,
    TextKey::new("settings.row.reset_calendar.label"),
    RESET_PAGE_HELP,
    TextKey::new("settings.row.reset_calendar.keywords"),
);
pub const ON_THE_BAR: RowCopy = copy(
    GROUP_ON_THE_BAR,
    TextKey::new("settings.row.on_the_bar.label"),
    TextKey::new("settings.row.on_the_bar.help"),
    TextKey::new("settings.row.on_the_bar.keywords"),
);

/// The calendar files' buttons and each file's state.
pub const CHOOSE_FILE: TextKey = TextKey::new("settings.calendar.choose_file");
pub const ADD_FILE: TextKey = TextKey::new("settings.calendar.add_file");
pub const REMOVE_FILE: TextKey = TextKey::new("settings.calendar.remove");
pub const FILE_UPDATED: TemplateKey<1> = TemplateKey::new("settings.calendar.updated", ["date"]);
pub const FILE_STALE: TemplateKey<1> = TemplateKey::new("settings.calendar.stale", ["date"]);
pub const FILE_NOT_READ: TextKey = TextKey::new("settings.calendar.not_read");
pub const FILE_MISSING: TextKey = TextKey::new("settings.calendar.missing");
pub const FILE_UNREADABLE: TextKey = TextKey::new("settings.calendar.unreadable");
pub const FILE_SAME_AS: TemplateKey<1> = TemplateKey::new("settings.calendar.same_as", ["number"]);
pub const FILE_OWN_FOLDER: TextKey = TextKey::new("settings.calendar.own_folder");
pub const FILE_NOT_LOCAL: TextKey = TextKey::new("settings.calendar.not_local");
pub const FILE_IN_USE: TextKey = TextKey::new("settings.calendar.in_use");
pub const NO_FILES: TextKey = TextKey::new("settings.calendar.no_files");
pub const FILE_LEFT_OUT: PluralKey<0> = PluralKey::new("settings.calendar.left_out", []);
/// Two notes one after the other, under a file.
pub const CAPTION_NOTES: TemplateKey<2> = TemplateKey::new("common.notes", ["first", "next"]);

/// The world clocks' lines and the field's words.
pub const NO_WORLD_CLOCKS: TextKey = TextKey::new("settings.world.none");
pub const WORLD_UNKNOWN_ZONE: TextKey = TextKey::new("settings.world.unknown_zone");
pub const WORLD_PLACEHOLDER: TextKey = TextKey::new("settings.world.placeholder");
pub const WORLD_NOT_A_PLACE: TextKey = TextKey::new("settings.world.not_a_place");
pub const WORLD_FULL: TextKey = TextKey::new("settings.world.full");

/// "On the bar"'s buttons.
pub const MOVE_UP: TextKey = TextKey::new("settings.on_the_bar.move_up");
pub const MOVE_DOWN: TextKey = TextKey::new("settings.on_the_bar.move_down");

/// The steps.
pub const STEP_FILE_CHOSEN: TemplateKey<1> =
    TemplateKey::new("settings.step.calendar_file_chosen", ["number"]);
pub const STEP_FILE_REMOVED: TemplateKey<1> =
    TemplateKey::new("settings.step.calendar_file_removed", ["number"]);
pub const STEP_WORLD_ADDED: TemplateKey<1> =
    TemplateKey::new("settings.step.world_clock_added", ["place"]);
pub const STEP_WORLD_REMOVED: TemplateKey<1> =
    TemplateKey::new("settings.step.world_clock_removed", ["place"]);
pub const STEP_MODULE_SHOWN: TemplateKey<1> =
    TemplateKey::new("settings.step.on_the_bar_shown", ["module"]);
pub const STEP_MODULE_HIDDEN: TemplateKey<1> =
    TemplateKey::new("settings.step.on_the_bar_hidden", ["module"]);
pub const STEP_MODULE_UP: TemplateKey<1> =
    TemplateKey::new("settings.step.on_the_bar_up", ["module"]);
pub const STEP_MODULE_DOWN: TemplateKey<1> =
    TemplateKey::new("settings.step.on_the_bar_down", ["module"]);
