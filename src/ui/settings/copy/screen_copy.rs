//! The words of the Screens page: its rows and choices, the screen map's
//! words, the edge cross, the steps a screen's change makes, and the lines
//! said when screens come and go. The Visibility rows are in
//! `visibility_copy`.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy, page_help};
use crate::locale::{TemplateKey, TextKey};

pub const PAGE_SCREENS: TextKey = TextKey::new("settings.page.screens");

const GROUP_SCREENS: TextKey = TextKey::new("settings.group.screens");
pub(super) const GROUP_THIS_SCREEN: TextKey = TextKey::new("settings.group.this_screen");
const GROUP_EVERY_SCREEN: TextKey = TextKey::new("settings.group.every_screen");
const GROUP_NOT_CONNECTED: TextKey = TextKey::new("settings.group.not_connected");

pub const SCREEN_MAP: RowCopy = copy(
    GROUP_SCREENS,
    TextKey::new("settings.row.screen_map.label"),
    TextKey::new("settings.row.screen_map.help"),
    TextKey::new("settings.row.screen_map.keywords"),
);
pub const IDENTIFY: TextKey = TextKey::new("settings.button.identify");

pub const SCREEN_BAR: RowCopy = copy(
    GROUP_THIS_SCREEN,
    TextKey::new("settings.row.screen_bar.label"),
    TextKey::new("settings.row.screen_bar.help"),
    TextKey::new("settings.row.screen_bar.keywords"),
);
pub const SCREEN_EDGE: RowCopy = copy(
    GROUP_THIS_SCREEN,
    TextKey::new("settings.row.screen_edge.label"),
    TextKey::new("settings.row.screen_edge.help"),
    TextKey::new("settings.row.screen_edge.keywords"),
)
.with_step(TextKey::new("settings.row.screen_edge.step"));
pub const SCREEN_THICKNESS: RowCopy = page_help(
    GROUP_THIS_SCREEN,
    TextKey::new("settings.row.screen_size.label"),
    TextKey::new("settings.row.screen_size.keywords"),
)
.with_step(TextKey::new("settings.row.screen_size.step"));
pub const SCREEN_WIDTH: RowCopy = SCREEN_THICKNESS;
pub const SCREEN_FORM: RowCopy = page_help(
    GROUP_THIS_SCREEN,
    TextKey::new("settings.row.screen_form.label"),
    TextKey::new("settings.row.screen_form.keywords"),
)
.with_step(TextKey::new("settings.row.screen_form.step"));
pub const SCREEN_CONTENT: RowCopy = copy(
    GROUP_THIS_SCREEN,
    TextKey::new("settings.row.screen_content.label"),
    TextKey::new("settings.row.screen_content.help"),
    TextKey::new("settings.row.screen_content.keywords"),
)
.with_step(TextKey::new("settings.row.screen_content.step"));
pub const SCREEN_WINDOWS: RowCopy = copy(
    GROUP_THIS_SCREEN,
    TextKey::new("settings.row.screen_windows.label"),
    TextKey::new("settings.row.screen_windows.help"),
    TextKey::new("settings.row.screen_windows.keywords"),
)
.with_step(TextKey::new("settings.row.screen_windows.step"));

/// A module's switch on a custom bar: its label is also its step name.
const fn module(label: TextKey) -> RowCopy {
    RowCopy {
        group: GROUP_THIS_SCREEN,
        label: Some(label),
        help: None,
        keywords: TextKey::new("settings.row.screen_module.keywords"),
        step: Some(label),
        detail: None,
    }
}
pub const MODULE_START_BUTTON: RowCopy =
    module(TextKey::new("settings.row.screen_module.start_button"));
pub const MODULE_HIVES: RowCopy = module(TextKey::new("settings.row.screen_module.hives"));
pub const MODULE_WINDOWS: RowCopy = module(TextKey::new("settings.row.screen_module.windows"));
pub const MODULE_MEDIA: RowCopy = module(TextKey::new("settings.row.screen_module.media"));
pub const MODULE_TELEMETRY: RowCopy = module(TextKey::new("settings.row.screen_module.telemetry"));
pub const MODULE_QUICK_SETTINGS: RowCopy = module(TextKey::new("settings.row.screen_module.quick_settings"));
pub const MODULE_CLOCK: RowCopy = module(TextKey::new("settings.row.screen_module.clock"));
pub const MODULE_DATE: RowCopy = module(TextKey::new("settings.row.screen_module.date"));
pub const MODULE_BELL: RowCopy = module(TextKey::new("settings.row.screen_module.bell"));
pub const MODULE_HISTORY: RowCopy = RowCopy {
    help: Some(TextKey::new("settings.row.screen_module.history_help")),
    ..module(TextKey::new("settings.row.screen_module.history"))
};
pub const MODULE_TRAY: RowCopy = module(TextKey::new("settings.row.screen_module.tray"));

pub const EDGE_EVERYWHERE: RowCopy = copy(
    GROUP_EVERY_SCREEN,
    TextKey::new("settings.row.edge_everywhere.label"),
    TextKey::new("settings.row.edge_everywhere.help"),
    TextKey::new("settings.row.edge_everywhere.keywords"),
);
pub const EDGE_EVERYWHERE_BUTTON: TextKey = TextKey::new("settings.button.edge_everywhere");
pub const NEW_SCREENS: RowCopy = copy(
    GROUP_EVERY_SCREEN,
    TextKey::new("settings.row.new_screens.label"),
    TextKey::new("settings.row.new_screens.help"),
    TextKey::new("settings.row.new_screens.keywords"),
)
.with_step(TextKey::new("settings.row.new_screens.step"));
pub const HOTKEY_SCREEN: RowCopy = copy(
    GROUP_EVERY_SCREEN,
    TextKey::new("settings.row.hotkey_screen.label"),
    TextKey::new("settings.row.hotkey_screen.help"),
    TextKey::new("settings.row.hotkey_screen.keywords"),
)
.with_step(TextKey::new("settings.row.hotkey_screen.step"));
pub const FULLSCREEN: RowCopy = copy(
    GROUP_EVERY_SCREEN,
    TextKey::new("settings.row.fullscreen.label"),
    TextKey::new("settings.row.fullscreen.help"),
    TextKey::new("settings.row.fullscreen.keywords"),
);
pub const NOT_CONNECTED: RowCopy = copy(
    GROUP_NOT_CONNECTED,
    TextKey::new("settings.row.not_connected.label"),
    TextKey::new("settings.row.not_connected.help"),
    TextKey::new("settings.row.not_connected.keywords"),
);
pub const FORGET: TextKey = TextKey::new("settings.button.forget");

// Choices.
pub const SAME_EVERYWHERE: TextKey = TextKey::new("settings.choice.same_everywhere");
pub const SCREEN_THICKNESS_CHOICES: &[TextKey] = &[
    SAME_EVERYWHERE,
    TextKey::new("settings.choice.thickness.small"),
    TextKey::new("settings.choice.thickness.medium"),
    TextKey::new("settings.choice.thickness.large"),
];
pub const SCREEN_WIDTH_CHOICES: &[TextKey] = &[
    SAME_EVERYWHERE,
    TextKey::new("settings.choice.width.slim"),
    TextKey::new("settings.choice.width.wide"),
];
pub const SCREEN_FORM_CHOICES: &[TextKey] = &[
    SAME_EVERYWHERE,
    TextKey::new("settings.choice.form.docked"),
    TextKey::new("settings.choice.form.islands"),
    TextKey::new("settings.choice.form.dock"),
];
pub const CONTENT_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.content.main"),
    TextKey::new("settings.choice.content.same_as_main"),
    TextKey::new("settings.choice.content.secondary"),
    TextKey::new("settings.choice.content.minimal"),
    TextKey::new("settings.choice.content.custom"),
];
/// A content choice's name alone, as a step and a remembered screen's line
/// say it, in the order of `CONTENT_CHOICES`.
pub const CONTENT_NAMES: &[TextKey] = &[
    TextKey::new("settings.choice.content_name.main"),
    TextKey::new("settings.choice.content_name.same_as_main"),
    TextKey::new("settings.choice.content_name.secondary"),
    TextKey::new("settings.choice.content_name.minimal"),
    TextKey::new("settings.choice.content_name.custom"),
];
pub const SCREEN_WINDOWS_CHOICES: &[TextKey] = &[
    SAME_EVERYWHERE,
    TextKey::new("settings.choice.screen_windows.this_screen"),
    TextKey::new("settings.choice.screen_windows.all_screens"),
    TextKey::new("settings.choice.screen_windows.main_and_this"),
];
pub const NEW_SCREENS_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.new_screens.secondary"),
    TextKey::new("settings.choice.new_screens.none"),
];
pub const HOTKEY_SCREEN_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.hotkey_screen.active_window"),
    TextKey::new("settings.choice.hotkey_screen.pointer"),
    TextKey::new("settings.choice.hotkey_screen.main"),
];

// The edges, as the cross and the steps name them.
pub const EDGE_TOP: TextKey = TextKey::new("settings.edge.top");
pub const EDGE_BOTTOM: TextKey = TextKey::new("settings.edge.bottom");
pub const EDGE_LEFT: TextKey = TextKey::new("settings.edge.left");
pub const EDGE_RIGHT: TextKey = TextKey::new("settings.edge.right");
/// The edges inside a sentence, in the order top, bottom, left, right.
pub const EDGES_IN_SENTENCE: [TextKey; 4] = [
    TextKey::new("settings.edge_in_sentence.top"),
    TextKey::new("settings.edge_in_sentence.bottom"),
    TextKey::new("settings.edge_in_sentence.left"),
    TextKey::new("settings.edge_in_sentence.right"),
];

// The screen map.
pub const SCREEN_META: TemplateKey<3> =
    TemplateKey::new("settings.screen.meta", ["width", "height", "scale"]);
pub const MAIN_TAG: TextKey = TextKey::new("settings.screen.main_tag");
pub const NO_BAR: TextKey = TextKey::new("settings.screen.no_bar");
pub const DISPLAY: TemplateKey<1> = TemplateKey::new("settings.screen.display", ["number"]);
pub const SOME_SCREEN: TextKey = TextKey::new("settings.screen.some_screen");
/// A remembered screen's line: its name, its content and its edge.
pub const REMEMBERED: TemplateKey<3> =
    TemplateKey::new("settings.screen.remembered", ["screen", "content", "edge"]);

// Help that replaces a screen row's own.
pub const LAST_BAR: TextKey = TextKey::new("settings.screen.last_bar");
pub const START_STAYS: TextKey = TextKey::new("settings.screen.start_stays");
pub const INNER_EDGE: TemplateKey<1> = TemplateKey::new("settings.screen.inner_edge", ["number"]);
pub const UNIDENTIFIABLE: TextKey = TextKey::new("settings.screen.unidentifiable");
pub const SCREEN_NUMBERS: TextKey = TextKey::new("settings.screen.numbers_change");
pub const TASKBAR_EDGE: TextKey = TextKey::new("settings.screen.taskbar_edge");
pub const POP_OUT_REFUSED: TextKey = TextKey::new("settings.screen.pop_out_refused");
pub const POP_OUT_TASKBAR_SLOT: TextKey = TextKey::new("settings.screen.pop_out_taskbar_slot");
pub const POP_OUT_INNER: TextKey = TextKey::new("settings.screen.pop_out_inner");

// Steps.
pub const STEP_SCREEN_CHOICE: TemplateKey<3> =
    TemplateKey::new("settings.step.screen_choice", ["setting", "choice", "number"]);
pub const STEP_SCREEN_ON: TemplateKey<2> =
    TemplateKey::new("settings.step.screen_on", ["setting", "number"]);
pub const STEP_SCREEN_OFF: TemplateKey<2> =
    TemplateKey::new("settings.step.screen_off", ["setting", "number"]);
pub const STEP_BAR_SHOWN: TemplateKey<1> =
    TemplateKey::new("settings.step.bar_shown", ["number"]);
pub const STEP_BAR_HIDDEN: TemplateKey<1> =
    TemplateKey::new("settings.step.bar_hidden", ["number"]);
pub const STEP_EDGE_EVERYWHERE: TemplateKey<1> =
    TemplateKey::new("settings.step.edge_everywhere", ["choice"]);
pub const STEP_FORGET_SCREEN: TemplateKey<1> =
    TemplateKey::new("settings.step.forget_screen", ["screen"]);

// The notice on a bar Hexway gave a screen of its own, and its buttons.
pub const NEW_SCREEN_LINE: TextKey = TextKey::new("screen_notice.added");
pub const NOTICE_SETTINGS: TextKey = TextKey::new("screen_notice.settings");
pub const NOTICE_CLOSE: TextKey = TextKey::new("screen_notice.close");

// A change waiting to be kept: the status line, its buttons, the chip on the
// bar, and what is said when it ends.
pub const GUARD_LINE: TemplateKey<1> = TemplateKey::new("settings.status.guard", ["seconds"]);
pub const GUARD_KEEP: TextKey = TextKey::new("settings.status.keep");
pub const GUARD_REVERT: TextKey = TextKey::new("settings.status.revert");
pub const GUARD_CHIP: TemplateKey<1> = TemplateKey::new("screen_notice.guard", ["seconds"]);
pub const KEPT: TemplateKey<1> = TemplateKey::new("settings.status.kept", ["step"]);
pub const REVERTED: TemplateKey<1> = TemplateKey::new("settings.status.reverted", ["step"]);
// Why a change was not made: it would leave no way to Start, a change still
// waits to be kept, or the countdown could not start.
pub const START_UNREACHABLE: TextKey = TextKey::new("settings.screen.start_unreachable");
pub const KEEP_FIRST: TextKey = TextKey::new("settings.screen.keep_first");
pub const GUARD_IMPOSSIBLE: TextKey = TextKey::new("settings.screen.guard_impossible");
// A screen whose bar shows so Start stays reachable, whatever its settings say.
pub const NET_HERE: TextKey = TextKey::new("settings.screen.net_here");
// What keeps Start reachable when no change could be refused: the bar shown
// on a screen, or only the hotkey left.
pub const NET_SHOWED: TemplateKey<1> = TemplateKey::new("settings.status.net_showed", ["number"]);
pub const NET_HOTKEY_ONLY: TextKey = TextKey::new("settings.status.net_hotkey_only");

// The line a bar says the first time it pops out on a screen, with Start's
// hotkey and without one.
pub const POP_OUT_LINE_HOTKEY: TemplateKey<1> =
    TemplateKey::new("screen_notice.pop_out_hotkey", ["chord"]);
pub const POP_OUT_LINE: TextKey = TextKey::new("screen_notice.pop_out");

// Move bar's chip while the bar waits to be dragged, with Esc and with
// another app holding Esc, and its button; the step a move to another
// screen makes.
pub const MOVE_BAR_LINE: TextKey = TextKey::new("screen_notice.move_bar");
pub const MOVE_BAR_LINE_NO_ESCAPE: TextKey = TextKey::new("screen_notice.move_bar_no_escape");
pub const STEP_MOVE_BAR: TemplateKey<2> =
    TemplateKey::new("settings.step.move_bar", ["number", "edge"]);
pub const MOVE_BAR_CANCEL: TextKey = TextKey::new("common.cancel");

// Lines said when screens change.
pub const SCREEN_DISCONNECTED: TemplateKey<1> =
    TemplateKey::new("settings.status.screen_disconnected", ["number"]);
pub const NOW_SECONDARY: TemplateKey<1> =
    TemplateKey::new("settings.status.now_secondary", ["number"]);
pub const FORGET_KEPT: TemplateKey<1> =
    TemplateKey::new("settings.status.forget_kept", ["screen"]);
