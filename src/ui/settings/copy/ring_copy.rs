//! The words of the Quick ring page: its rows, its items' card, and the sheet
//! that adds an item.

// -- Crate Imports --
use super::chrome::PAGE_HIVES;
use super::ring_hotkey_copy::RING_HOTKEY_STEP;
use super::row_copy::{GROUP_RESET, RowCopy, copy, page_label};
use super::screen_tools_copy::PAGE_SCREEN_TOOLS;
use crate::locale::{TemplateKey, TextKey};

pub const PAGE_QUICK_RING: TextKey = TextKey::new("settings.page.quick_ring");

// ########
// # Rows #
// ########

/// The card of the items, whose label and help only search shows.
pub const RING_ITEMS: RowCopy = copy(
    TextKey::new("settings.group.ring_items"),
    TextKey::new("settings.row.ring_items.label"),
    TextKey::new("settings.row.ring_items.help"),
    TextKey::new("settings.row.ring_items.keywords"),
);
pub const RING_PAGE_HOTKEY: RowCopy = copy(
    TextKey::new("settings.group.ring_opens"),
    TextKey::new("settings.row.ring_page_hotkey.label"),
    TextKey::new("settings.row.ring_hotkey.help"),
    TextKey::new("settings.row.ring_hotkey.keywords"),
)
.with_step(RING_HOTKEY_STEP);
pub const RING_SIDE_BUTTON: RowCopy = copy(
    TextKey::new("settings.group.ring_opens"),
    TextKey::new("settings.row.ring_side_button.label"),
    TextKey::new("settings.row.ring_side_button.help"),
    TextKey::new("settings.row.ring_side_button.keywords"),
)
.with_step(TextKey::new("settings.row.ring_side_button.step"));
/// Which side button it is, shown while one opens the ring.
pub const RING_SIDE_CHOICE: RowCopy = copy(
    TextKey::new("settings.group.ring_opens"),
    TextKey::new("settings.row.ring_side_choice.label"),
    TextKey::new("settings.row.ring_side_choice.help"),
    TextKey::new("settings.row.ring_side_choice.keywords"),
)
.with_step(TextKey::new("settings.row.ring_side_choice.step"));
pub const RING_SIDE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.ring_side_choice.back"),
    TextKey::new("settings.choice.ring_side_choice.forward"),
];
pub const RING_SHAPE: RowCopy = copy(
    TextKey::new("settings.group.ring_shape"),
    TextKey::new("settings.row.ring_shape.label"),
    TextKey::new("settings.row.ring_shape.help"),
    TextKey::new("settings.row.ring_shape.keywords"),
)
.with_step(TextKey::new("settings.row.ring_shape.step"));
pub const RING_SHAPE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.ring_shape.comb"),
    TextKey::new("settings.choice.ring_shape.signposts"),
];
pub const RING_SIZE: RowCopy = copy(
    TextKey::new("settings.group.size"),
    TextKey::new("settings.row.ring_size.label"),
    TextKey::new("settings.row.ring_size.help"),
    TextKey::new("settings.row.ring_size.keywords"),
)
.with_step(TextKey::new("settings.row.ring_size.step"));
pub const RING_SIZE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.ring_size.small"),
    TextKey::new("settings.choice.ring_size.medium"),
    TextKey::new("settings.choice.ring_size.large"),
];
pub const RESET_QUICK_RING: RowCopy = page_label(
    GROUP_RESET,
    TextKey::new("settings.row.reset_quick_ring.help"),
    TextKey::new("settings.row.reset_quick_ring.keywords"),
);

// #############
// # The items #
// #############

pub const RING_EMPTY_TITLE: TextKey = TextKey::new("settings.ring.empty_title");
pub const RING_ADD: TextKey = TextKey::new("settings.ring.add");
pub const RING_SUGGEST: TextKey = TextKey::new("settings.ring.suggest");
pub const RING_EDIT_SECOND: TextKey = TextKey::new("settings.ring.edit_second");
pub const RING_UP: TextKey = TextKey::new("settings.ring.up");
pub const RING_DOWN: TextKey = TextKey::new("settings.ring.down");
pub const RING_COUNT: TemplateKey<2> = TemplateKey::new("settings.ring.held", ["held", "most"]);
pub const RING_LEAVES_EMPTY: TextKey = TextKey::new("settings.ring.leaves_empty");
pub const RING_BACK_TO_FIRST: TextKey = TextKey::new("settings.ring.back_to_first");
/// What the history calls every change to the items.
pub const STEP_RING_ITEMS: TextKey = TextKey::new("settings.step.ring_items");
pub const RING_REMOVED: TemplateKey<1> = TemplateKey::new("settings.ring.removed", ["name"]);
/// The ring a path was picked for went meanwhile.
pub const RING_GONE: TextKey = TextKey::new("settings.ring.gone");
pub const RING_FULL: TextKey = TextKey::new("settings.ring.full");
/// The name the suggested set gives its second ring.
pub const RING_CAPTURE: TextKey = TextKey::new("settings.ring.capture");

// What an item opens.
pub const RING_KIND_APP: TextKey = TextKey::new("start.results.kind_app");
pub const RING_KIND_COMMAND: TextKey = TextKey::new("start.tile.line_command");
pub const RING_KIND_ROUTINE: TextKey = TextKey::new("start.tile.line_routine");
pub const RING_KIND_LAUNCHER: TextKey = TextKey::new("start.tile.line_launcher");
pub const RING_KIND_HIVE: TextKey = TextKey::new("editor.step_kind.hive");
pub const RING_KIND_FILE: TextKey = TextKey::new("settings.ring.kind_file");
pub const RING_KIND_WEBSITE: TextKey = TextKey::new("settings.ring.kind_website");
pub const RING_KIND_ACTION: TextKey = TextKey::new("settings.ring.kind_action");
pub const RING_KIND_SECOND: TextKey = TextKey::new("settings.ring.kind_second");
/// {kind}: what the item opens; {why}: why it cannot run.
pub const RING_KIND_WHY: TemplateKey<2> = TemplateKey::new("settings.ring.kind_why", ["kind", "why"]);

// #################
// # The add sheet #
// #################

pub const RING_SHEET_TITLE: TemplateKey<1> = TemplateKey::new("settings.ring.sheet_title", ["slot"]);
pub const RING_SHEET_TITLE_SECOND: TemplateKey<2> =
    TemplateKey::new("settings.ring.sheet_title_second", ["ring", "slot"]);
pub const RING_FILTERS: &[TextKey] = &[
    TextKey::new("settings.ring.filter_all"),
    TextKey::new("settings.ring.filter_commands"),
    TextKey::new("settings.ring.filter_routines"),
    PAGE_HIVES,
    PAGE_SCREEN_TOOLS,
    TextKey::new("settings.ring.filter_apps"),
    TextKey::new("settings.ring.filter_actions"),
];
pub const RING_SECOND: TextKey = TextKey::new("settings.ring.second");
pub const RING_SECOND_HELP: TextKey = TextKey::new("settings.ring.second_help");
pub const RING_SECOND_NAME: TextKey = TextKey::new("settings.ring.second_name");
pub const RING_SECOND_ADD: TextKey = TextKey::new("settings.ring.second_add");
pub const RING_NOT_OFFERED: TextKey = TextKey::new("settings.ring.not_offered");
