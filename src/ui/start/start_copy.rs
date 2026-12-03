//! Start's words, apart from its menus: the search row, the result sections
//! and their hints, the answer card, the footer's key hints, Home's headers,
//! the empty page, edit mode's toolbar, a tile's line and its states, and the
//! ask before a run.

// -- Crate Imports --
use super::Start;
use crate::locale::{PluralKey, TemplateKey, TextKey};

impl Start {
    /// A piece of Start's text in the language of this open.
    pub(super) fn text(&self, key: TextKey) -> &'static str {
        self.catalog.text(key)
    }
}

// The search row and the results.
pub(super) const SEARCH_PLACEHOLDER: TextKey = TextKey::new("start.search.placeholder");
/// The empty search row beside the person's picture. {name}: their first name.
pub(super) const SEARCH_GREETING: TemplateKey<1> = TemplateKey::new("start.search.greeting", ["name"]);
pub(super) const HEADER_WINDOWS: TextKey = TextKey::new("start.results.windows");
pub(super) const HEADER_APPS: TextKey = TextKey::new("start.results.apps");
pub(super) const HEADER_COMMANDS: TextKey = TextKey::new("start.results.commands");
pub(super) const HEADER_ROUTINES: TextKey = TextKey::new("start.results.routines");
pub(super) const HEADER_ACTIONS: TextKey = TextKey::new("start.results.actions");
pub(super) const HEADER_TRAY: TextKey = TextKey::new("start.results.tray");
pub(super) const HINT_OPEN: TextKey = TextKey::new("start.results.hint_open");
pub(super) const HINT_RUN: TextKey = TextKey::new("start.results.hint_run");
pub(super) const HINT_SWITCH: TextKey = TextKey::new("start.results.hint_switch");
pub(super) const KIND_APP: TextKey = TextKey::new("start.results.kind_app");
pub(super) const KIND_LAUNCHER: TextKey = TextKey::new("start.results.kind_launcher");
pub(super) const KIND_ACTION: TextKey = TextKey::new("start.results.kind_action");
pub(super) const KIND_TRAY_ICON: TextKey = TextKey::new("start.results.kind_tray_icon");
pub(super) const UNREADABLE_STEP: TextKey = TextKey::new("start.results.unreadable_step");
pub(super) const NO_MATCHES: TemplateKey<1> =
    TemplateKey::new("start.results.no_matches", ["query"]);
pub(super) const NO_MATCHES_HINT: TextKey = TextKey::new("start.results.no_matches_hint");
pub(in crate::ui) const ENTER_TO_COPY: TextKey = TextKey::new("start.results.enter_to_copy");
pub(super) const OPEN_IN_CONVERTER: TextKey = TextKey::new("start.results.open_in_converter");
/// The converter action's second line, and the row that opens the converter
/// on a typed value and unit with its own two lines.
pub(super) const CONVERTER_SUBTITLE: TextKey = TextKey::new("action.converter_subtitle");
pub(super) const CONVERT_VALUE: TemplateKey<1> = TemplateKey::new("start.results.convert_value", ["value"]);
pub(super) const CONVERT_VALUE_LINE: TemplateKey<1> =
    TemplateKey::new("start.results.convert_value_line", ["value"]);
pub(super) const RESULT_COUNT: PluralKey<0> = PluralKey::new("start.results.count", []);
pub(super) const KEY_SELECT: TextKey = TextKey::new("start.footer.select");
pub(super) const KEY_OPEN: TextKey = TextKey::new("start.footer.open");
pub(super) const KEY_COPY: TextKey = TextKey::new("start.footer.copy");
pub(super) const KEY_CONVERTER: TextKey = TextKey::new("start.footer.converter");
pub(super) const KEY_CLOSE: TextKey = TextKey::new("start.footer.close");
/// A drop or a move the page has no room for.
pub(super) const NO_ROOM: TextKey = TextKey::new("start.refusal.no_room");
/// A group or a label dropped into a group's panel.
pub(super) const GROUPS_HOLD_TILES: TextKey = TextKey::new("start.refusal.groups_hold_tiles");

// Home and All apps.
pub(super) const PAGE_NUMBER: TemplateKey<1> = TemplateKey::new("start.page.number", ["number"]);
pub(super) const PAGE_CONSOLE: TemplateKey<1> = TemplateKey::new("start.page.console", ["number"]);
pub(super) const PAGE_CONSOLE_NAMED: TemplateKey<2> =
    TemplateKey::new("start.page.console_named", ["number", "name"]);
pub(super) const ALL_APPS: TextKey = TextKey::new("start.home.all_apps");
pub(super) const PINNED: TextKey = TextKey::new("start.home.pinned");
pub(super) const EMPTY_PAGE: TextKey = TextKey::new("start.home.empty_page");
pub(super) const EMPTY_PAGE_HINT: TextKey = TextKey::new("start.home.empty_page_hint");
pub(super) const EDIT: TextKey = TextKey::new("start.home.edit");
pub(super) const NEW_PAGE: TextKey = TextKey::new("start.home.new_page");
pub(super) const LOADING_APPS: TextKey = TextKey::new("start.all_apps.loading");
pub(super) const NEW_APP: TextKey = TextKey::new("start.all_apps.new");
pub(super) const APP_COUNT: PluralKey<0> = PluralKey::new("start.all_apps.count", []);
pub(super) const FOLDER_APPS: PluralKey<0> = PluralKey::new("start.folder.apps", []);

// Edit mode's toolbar and footer line.
pub(super) const DONE: TextKey = TextKey::new("start.toolbar.done");
pub(super) const ADD_PAGE: TextKey = TextKey::new("start.toolbar.add_page");
pub(super) const RETRY: TextKey = TextKey::new("start.toolbar.retry");
pub(super) const NOT_SAVED: TextKey = TextKey::new("start.toolbar.not_saved");
pub(super) const NOT_SAVED_LINE: TextKey = TextKey::new("start.toolbar.not_saved_line");
pub(super) const SAVED: TextKey = TextKey::new("start.toolbar.saved");
pub(super) const UNDO: TextKey = TextKey::new("common.undo");
pub(super) const REDO: TextKey = TextKey::new("common.redo");
/// The page bar line's chip that turns to the page it names.
pub(super) const SHOW_PAGE: TextKey = TextKey::new("start.layout.show");

// A tile's line under its name, and why it cannot open.
pub(super) const OPENS: TemplateKey<1> = TemplateKey::new("start.tile.opens", ["target"]);
pub(super) const LINE_ACTION: TextKey = TextKey::new("start.tile.line_action");
pub(super) const LINE_LAUNCHER: TextKey = TextKey::new("start.tile.line_launcher");
pub(super) const LINE_COMMAND: TextKey = TextKey::new("start.tile.line_command");
pub(super) const LINE_ROUTINE: TextKey = TextKey::new("start.tile.line_routine");
pub(super) const RUNNING_WINDOWS: PluralKey<0> = PluralKey::new("start.tile.windows", []);
pub(super) const UNAVAILABLE: TextKey = TextKey::new("name.unavailable");
pub(super) const NOT_INSTALLED: TextKey = TextKey::new("start.tile.not_installed");
pub(super) const NOT_FOUND: TextKey = TextKey::new("start.tile.not_found");
pub(super) const DRIVE_UNAVAILABLE: TextKey = TextKey::new("start.tile.drive_unavailable");
/// A built-in action a policy turns off, in the few words a tile holds, and
/// the whole reason the footer gives when it is clicked.
pub(super) const TURNED_OFF_SHORT: TextKey = TextKey::new("start.tile.turned_off");
pub(super) const CONTROL_PANEL_OFF: TextKey = TextKey::new("start.tile.control_panel_off");
/// The full reason a result or a chip's tip gives.
pub(super) const TURNED_OFF: TextKey = TextKey::new("start.account.turned_off");

// Groups and labels, and the drag's cue.
pub(super) const DRAG_TILES_HERE: TextKey = TextKey::new("start.folder.drag_here");
pub(super) const EMPTY_GROUP: TextKey = TextKey::new("start.folder.empty");
pub(super) const HOLD_TO_GROUP: TextKey = TextKey::new("start.cue.hold_to_group");
pub(super) const RELEASE_TO_GROUP: TextKey = TextKey::new("start.cue.release_to_group");
pub(super) const HOLD_TO_ADD: TextKey = TextKey::new("start.cue.hold_to_add");
pub(super) const RELEASE_TO_ADD: TextKey = TextKey::new("start.cue.release_to_add");
pub(super) const SIZE_READOUT: TemplateKey<2> = TemplateKey::new("start.size_name.cells", ["columns", "rows"]);
pub(super) const TILES_PICKED: PluralKey<0> = PluralKey::new("start.picks.count", []);
pub(super) const MAKE_A_GROUP: TextKey = TextKey::new("start.picks.make_group");
pub(super) const LABEL_DEFAULT: TextKey = TextKey::new("name.label_default");

// The side panel.
/// What an empty middle says out of edit mode.
pub(super) const SIDE_EMPTY: TextKey = TextKey::new("start.side.empty");
// Its editing: "+ Add" and that menu's rows, an empty icon row's line, an
// item's own rows, and the panel's own menu.
pub(super) const SIDE_ADD: TextKey = TextKey::new("start.side.add");
pub(super) const DRAG_ACTIONS_HERE: TextKey = TextKey::new("start.side.drag_actions_here");
// Why a tile is not copied into the panel: it is there already, `config.ini`
// sets it, or it ends the session.
pub(super) const HELD: TextKey = TextKey::new("start.side.held");
pub(super) const LAUNCHER_STAYS: TextKey = TextKey::new("start.side.launcher");
pub(super) const ENDS_SESSION: TextKey = TextKey::new("start.side.ends_session");
pub(super) const PLACES: TextKey = TextKey::new("start.side.places");
pub(super) const TOOLS: TextKey = TextKey::new("start.side.tools");
pub(super) const QUICK_COMMAND: TextKey = TextKey::new("start.side.quick_command");
pub(super) const ROUTINE: TextKey = TextKey::new("start.side.routine");
pub(super) const ICON_ROW: TextKey = TextKey::new("start.side.icon_row");
pub(super) const DIVIDER: TextKey = TextKey::new("start.side.divider");
pub(super) const SHOW_AS_ICON: TextKey = TextKey::new("start.side.show_as_icon");
pub(super) const SHOW_WITH_NAME: TextKey = TextKey::new("start.side.show_with_name");
pub(super) const MOVE_UP: TextKey = TextKey::new("start.side.move_up");
pub(super) const MOVE_DOWN: TextKey = TextKey::new("start.side.move_down");
pub(super) const REMOVE_ICON_ROW: TextKey = TextKey::new("start.side.remove_icon_row");
pub(super) const REMOVE_DIVIDER: TextKey = TextKey::new("start.side.remove_divider");
pub(super) const PUT_LEFT: TextKey = TextKey::new("start.side.put_left");
pub(super) const PUT_RIGHT: TextKey = TextKey::new("start.side.put_right");
/// Why a drag over a full icon row is refused, and a group's, a label's or a
/// tab panel's over the side panel.
pub(super) const ROW_FULL: TextKey = TextKey::new("start.side.row_full");
pub(super) const GRID_ONLY: TextKey = TextKey::new("start.side.grid_only");

// An item a screen of fewer rows shows away from home: where it lives.
pub(super) const VISITING_ROW: TemplateKey<3> =
    TemplateKey::new("start.layout.visiting_row", ["row", "page", "rows"]);
pub(super) const VISITING_ROWS: TemplateKey<4> =
    TemplateKey::new("start.layout.visiting_rows", ["first", "last", "page", "rows"]);

// Tab panels.
pub(super) const EMPTY_TAB: TextKey = TextKey::new("start.panel.empty_tab");
pub(super) const MORE_TABS: TextKey = TextKey::new("start.panel.more_tabs");
pub(super) const TOO_SMALL_FOR: TemplateKey<1> = TemplateKey::new("start.panel.too_small_for", ["tab"]);

// The ask before a run.
/// The ask's title. {name}: what it runs, trimmed first when the title is long.
pub(super) const ASK_TITLE: TemplateKey<1> = TemplateKey::new("trust.title", ["name"]);
pub(super) const ASK_TRUST: TextKey = TextKey::new("trust.button.trust");
pub(super) const ASK_RUN_ONCE: TextKey = TextKey::new("trust.button.run_once");
pub(super) const ASK_RUN_ALL: TextKey = TextKey::new("trust.button.run_all");
pub(super) const ASK_CANCEL: TextKey = TextKey::new("common.confirm_no");
pub(super) const ASK_CUE_MORE_TO_TRUST: TemplateKey<3> =
    TemplateKey::new("trust.cue.more_to_trust", ["first", "last", "steps"]);
pub(super) const ASK_CUE_MORE: TemplateKey<3> =
    TemplateKey::new("trust.cue.more", ["first", "last", "steps"]);
pub(super) const ASK_CUE_END: TemplateKey<3> =
    TemplateKey::new("trust.cue.end", ["first", "last", "steps"]);

/// An inline confirm's button that does it. {verb}: the confirm's own verb.
pub(super) const CONFIRM_YES: TemplateKey<1> = TemplateKey::new("common.confirm_yes", ["verb"]);
pub(super) const CONFIRM_NO: TextKey = TextKey::new("common.confirm_no");
