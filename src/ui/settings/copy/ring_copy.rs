//! The words of the Quick ring page: its rows, its items' card, and the sheet
//! that adds an item.

// -- Crate Imports --
use super::chrome::PAGE_HIVES;
use super::ring_hotkey_copy::RING_HOTKEY_STEP;
use super::row_copy::{GROUP_RESET, RowCopy, copy, page_label};
use super::screen_tools_copy::PAGE_MODULES;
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
/// The click with keys held: its switch, then the keys and the button, shown
/// while it opens the ring.
pub const RING_CLICK: RowCopy = copy(
    TextKey::new("settings.group.ring_opens"),
    TextKey::new("settings.row.ring_click.label"),
    TextKey::new("settings.row.ring_click.help"),
    TextKey::new("settings.row.ring_click.keywords"),
)
.with_step(TextKey::new("settings.row.ring_click.step"));
pub const RING_CLICK_KEYS: RowCopy = copy(
    TextKey::new("settings.group.ring_opens"),
    TextKey::new("settings.row.ring_click_keys.label"),
    TextKey::new("settings.row.ring_click_keys.help"),
    TextKey::new("settings.row.ring_click_keys.keywords"),
)
.with_step(TextKey::new("settings.row.ring_click_keys.step"));
pub const RING_CLICK_KEY_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.ring_click_keys.control"),
    TextKey::new("settings.choice.ring_click_keys.alt"),
    TextKey::new("settings.choice.ring_click_keys.shift"),
];
/// What the history calls each key, in the same order.
pub const RING_CLICK_KEY_STEPS: &[TextKey] = &[
    TextKey::new("settings.row.ring_click_control.step"),
    TextKey::new("settings.row.ring_click_alt.step"),
    TextKey::new("settings.row.ring_click_shift.step"),
];
pub const RING_CLICK_BUTTON: RowCopy = copy(
    TextKey::new("settings.group.ring_opens"),
    TextKey::new("settings.row.ring_click_button.label"),
    TextKey::new("settings.row.ring_click_button.help"),
    TextKey::new("settings.row.ring_click_button.keywords"),
)
.with_step(TextKey::new("settings.row.ring_click_button.step"));
pub const RING_CLICK_BUTTONS: &[TextKey] = &[
    TextKey::new("settings.choice.ring_click_button.left"),
    TextKey::new("settings.choice.ring_click_button.right"),
    TextKey::new("settings.choice.ring_click_button.middle"),
];
/// Why a click with Ctrl or Shift and the left button is better avoided.
pub const RING_CLICK_SELECTS: TextKey = TextKey::new("settings.reason.ring_click_selects");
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
pub const RING_COUNT: TemplateKey<2> = TemplateKey::new("settings.ring.held", ["held", "most"]);
pub const RING_STAYS: TextKey = TextKey::new("settings.ring.stays");
/// The two ways the card shows the items.
pub const RING_VIEWS: [TextKey; 2] = [TextKey::new("settings.ring.view_ring"), TextKey::new("settings.ring.view_list")];
pub const STEP_RING_EDITOR: TextKey = TextKey::new("settings.step.ring_editor");
pub const RING_ADD_HERE: TextKey = TextKey::new("settings.ring.add_here");
// The strip under the ring, about the chosen item.
pub const RING_HINT: TextKey = TextKey::new("settings.ring.hint");
pub const RING_REMOVE: TextKey = TextKey::new("settings.ring.remove");
pub const RING_AGAIN: TextKey = TextKey::new("settings.ring.again");
/// {name}: the second ring.
pub const RING_INTO: TemplateKey<1> = TemplateKey::new("settings.ring.into", ["name"]);
pub const RING_INTO_ONE: TextKey = TextKey::new("settings.ring.into_one");
pub const RING_OUT: TextKey = TextKey::new("settings.ring.out");
// What letting a dragged item go would do.
pub const RING_DROP_HOME: TextKey = TextKey::new("settings.ring.drop_home");
pub const RING_DROP_REMOVE: TemplateKey<1> = TemplateKey::new("settings.ring.drop_remove", ["name"]);
pub const RING_DROP_CLOSE: TextKey = TextKey::new("settings.ring.drop_close");
pub const RING_DROP_INTO: TemplateKey<1> = TemplateKey::new("settings.ring.drop_into", ["name"]);
pub const RING_DROP_OUT: TextKey = TextKey::new("settings.ring.drop_out");
pub const RING_DROP_SWAP: TemplateKey<1> = TemplateKey::new("settings.ring.drop_swap", ["name"]);
pub const RING_DROP_GAP: TemplateKey<2> = TemplateKey::new("settings.ring.drop_gap", ["first", "second"]);
pub const RING_DROP_EDGE: TextKey = TextKey::new("settings.ring.drop_edge");
pub const RING_DROP_SLOT: TemplateKey<1> = TemplateKey::new("settings.ring.drop_slot", ["slot"]);
// Said with its Undo after a change.
pub const RING_MOVED: TemplateKey<2> = TemplateKey::new("settings.ring.moved", ["name", "slot"]);
pub const RING_SWAPPED: TemplateKey<2> = TemplateKey::new("settings.ring.swapped", ["first", "second"]);
pub const RING_WENT_INTO: TemplateKey<2> = TemplateKey::new("settings.ring.went_into", ["name", "ring"]);
pub const RING_WENT_OUT: TemplateKey<1> = TemplateKey::new("settings.ring.went_out", ["name"]);
pub const RING_SHUT: TemplateKey<1> = TemplateKey::new("settings.ring.shut", ["slot"]);
pub const RING_DEEP: TextKey = TextKey::new("settings.ring.deep");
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
pub const RING_SHEET_BETWEEN: TemplateKey<2> = TemplateKey::new("settings.ring.sheet_between", ["first", "second"]);
pub const RING_SHEET_AGAIN: TemplateKey<1> = TemplateKey::new("settings.ring.sheet_again", ["slot"]);
pub const RING_FILTERS: &[TextKey] = &[
    TextKey::new("settings.ring.filter_all"),
    TextKey::new("settings.ring.filter_commands"),
    TextKey::new("settings.ring.filter_routines"),
    PAGE_HIVES,
    PAGE_MODULES,
    TextKey::new("settings.ring.filter_apps"),
    TextKey::new("settings.ring.filter_actions"),
];
pub const RING_SECOND: TextKey = TextKey::new("settings.ring.second");
pub const RING_SECOND_HELP: TextKey = TextKey::new("settings.ring.second_help");
pub const RING_SECOND_NAME: TextKey = TextKey::new("settings.ring.second_name");
pub const RING_SECOND_ADD: TextKey = TextKey::new("settings.ring.second_add");
pub const RING_NOT_OFFERED: TextKey = TextKey::new("settings.ring.not_offered");
