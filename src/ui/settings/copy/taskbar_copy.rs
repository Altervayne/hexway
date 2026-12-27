//! The words of the Windows taskbar page: the switch that replaces the
//! Windows taskbar, what changes and what must be on the bar first, Replace
//! now and Not now, the trial's Keep and Bring it back, the way back with its
//! floor, the lines the takeover says on the run chip and the status line,
//! and the question its guardian asks when Hexway stops responding.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy, page_label};
use super::sheet_copy::{CHANGES_SHEET, WAY_BACK_SHEET};
use crate::locale::{TemplateKey, TextKey};

pub const PAGE_TASKBAR: TextKey = TextKey::new("settings.page.taskbar");

const GROUP_TASKBAR: TextKey = TextKey::new("settings.group.taskbar");
const GROUP_TASKBAR_WAY_BACK: TextKey = TextKey::new("settings.group.taskbar_way_back");

// The switch, and what its help says in each state.
pub const REPLACE_TASKBAR: RowCopy = copy(
    GROUP_TASKBAR,
    TextKey::new("settings.row.replace_taskbar.label"),
    TextKey::new("settings.row.replace_taskbar.help"),
    TextKey::new("settings.row.replace_taskbar.keywords"),
)
.with_detail(&CHANGES_SHEET);
pub const REPLACE_FLOW: TextKey = TextKey::new("settings.row.replace_taskbar.flow");
pub const REPLACE_ROW_TRIAL: TemplateKey<1> = TemplateKey::new("settings.row.replace_taskbar.trial", ["seconds"]);
pub const REPLACE_ROW_UPDATE_TRIAL: TemplateKey<1> =
    TemplateKey::new("settings.row.replace_taskbar.update_trial", ["seconds"]);
pub const REPLACE_ROW_KEPT: TextKey = TextKey::new("settings.row.replace_taskbar.kept");
pub const REPLACE_ROW_CRASHED: TextKey = TextKey::new("settings.row.replace_taskbar.crashed");
/// The takeover and its trial as the run chip and the status line say them.
pub const REPLACE_KEPT: TextKey = TextKey::new("taskbar.kept");
/// The sentence after it: apps open before the replacement keep their badges
/// on the Windows taskbar until restarted.
pub const REPLACE_KEPT_BADGES: TextKey = TextKey::new("taskbar.kept_badges");
pub const REPLACE_TRIAL: TemplateKey<1> = TemplateKey::new("taskbar.trial", ["seconds"]);
pub const REPLACE_UPDATE_TRIAL: TemplateKey<1> = TemplateKey::new("taskbar.update_trial", ["seconds"]);
pub const REPLACE_UNAVAILABLE: TextKey = TextKey::new("settings.row.replace_taskbar.unavailable");
pub const REPLACE_LOCKED: TemplateKey<1> = TemplateKey::new("settings.row.replace_taskbar.locked", ["line"]);

// What changes, in one line; its sheet says it in full.
pub const TASKBAR_CHANGES: RowCopy = copy(
    GROUP_TASKBAR,
    TextKey::new("settings.row.taskbar_changes.label"),
    TextKey::new("settings.row.taskbar_changes.help"),
    TextKey::new("settings.row.taskbar_changes.keywords"),
)
.with_detail(&CHANGES_SHEET);

// What must be on the main bar first.
pub const TASKBAR_CHECKLIST: RowCopy = copy(
    GROUP_TASKBAR,
    TextKey::new("settings.row.taskbar_checklist.label"),
    TextKey::new("settings.row.taskbar_checklist.help"),
    TextKey::new("settings.row.taskbar_checklist.keywords"),
);
pub const CHECKLIST_MISSING: TextKey = TextKey::new("settings.row.taskbar_checklist.missing");
/// The check's label while some are missing.
pub const CHECKLIST_WAITING: TextKey = TextKey::new("settings.row.taskbar_checklist.waiting");
pub const ADD_THEM: TextKey = TextKey::new("taskbar.add_them");

// Replace now and Not now.
pub const REPLACE_NOW: RowCopy = copy(
    super::nav_copy::GROUP_READY,
    TextKey::new("settings.row.replace_now.label"),
    TextKey::new("settings.row.replace_now.help"),
    TextKey::new("settings.row.replace_now.keywords"),
);
pub const REPLACE_NOW_BUTTON: TextKey = TextKey::new("taskbar.replace_now");
pub const NOT_NOW: RowCopy = copy(
    super::nav_copy::GROUP_READY,
    TextKey::new("settings.row.not_now.label"),
    TextKey::new("settings.row.not_now.help"),
    TextKey::new("settings.row.not_now.keywords"),
);
pub const NOT_NOW_BUTTON: TextKey = TextKey::new("taskbar.not_now");

// The trial's answers.
pub const KEEP_TASKBAR: RowCopy = copy(
    GROUP_TASKBAR,
    TextKey::new("settings.row.keep_taskbar.label"),
    TextKey::new("settings.row.keep_taskbar.help"),
    TextKey::new("settings.row.keep_taskbar.keywords"),
);
pub const KEEP_BUTTON: TextKey = TextKey::new("taskbar.keep");
pub const BRING_TASKBAR_BACK: RowCopy = copy(
    GROUP_TASKBAR,
    TextKey::new("settings.row.bring_taskbar_back.label"),
    TextKey::new("settings.row.bring_taskbar_back.help"),
    TextKey::new("settings.row.bring_taskbar_back.keywords"),
);
pub const BRING_BACK_BUTTON: TextKey = TextKey::new("taskbar.bring_back");

// The way back, and the Windows taskbar settings.
pub const TASKBAR_WAY_BACK: RowCopy = copy(
    GROUP_TASKBAR_WAY_BACK,
    TextKey::new("settings.row.taskbar_way_back.label"),
    TextKey::new("settings.row.taskbar_way_back.help"),
    TextKey::new("settings.row.taskbar_way_back.keywords"),
)
.with_detail(&WAY_BACK_SHEET);
pub const TASKBAR_WAY_BACK_HELP: TextKey = TextKey::new("settings.row.taskbar_way_back.help");
/// Get started's first row while Hexway holds the taskbar's place, and its
/// line.
pub const WELCOME_REPLACING: TextKey = TextKey::new("taskbar.welcome");
pub const WELCOME_REPLACING_HELP: TextKey = TextKey::new("settings.row.welcome.replacing");
pub const TASKBAR_WINDOWS: RowCopy = copy(
    GROUP_TASKBAR_WAY_BACK,
    TextKey::new("settings.row.taskbar_windows.label"),
    TextKey::new("settings.row.taskbar_windows.help"),
    TextKey::new("settings.row.taskbar_windows.keywords"),
);

// The lines the takeover says.
pub const TASKBAR_BACK_LINE: TextKey = TextKey::new("taskbar.back");
pub const TASKBAR_CRASHED: TextKey = TextKey::new("taskbar.crash");
pub const TASKBAR_NOT_HIDDEN: TextKey = TextKey::new("taskbar.could_not_hide");
pub const TASKBAR_KEEPS_COMING_BACK: TextKey = TextKey::new("taskbar.keeps_coming_back");
pub const TASKBAR_FAILED: TextKey = TextKey::new("taskbar.failed");
pub const TASKBAR_NOT_PUT_BACK: TextKey = TextKey::new("taskbar.not_put_back");
pub const TASKBAR_UNREADABLE: TextKey = TextKey::new("taskbar.unreadable");
pub const STATUS_NET_REFUSED: TextKey = TextKey::new("taskbar.status_net");
pub const NET_STATUS_SHOWED: TemplateKey<1> = TemplateKey::new("taskbar.net_showed", ["number"]);

// The takeover's words on other pages.
/// After Quit Hexway's question while Hexway holds the taskbar's place.
pub const QUIT_TASKBAR_BACK: TextKey = TextKey::new("taskbar.quit");
/// Windows silently removed the Windows key hook; it was reinstalled (WK-12).
pub const WIN_KEY_HOOK_BACK: TextKey = TextKey::new("taskbar.win_key_hook_back");
/// Windows removed it a second time within a minute: it stays off until the
/// next start (WK-12).
pub const WIN_KEY_HOOK_GONE: TextKey = TextKey::new("taskbar.win_key_hook_gone");
/// Win+V was turned on for Hexboard while Windows keeps a history of its own.
pub const WIN_V_WINDOWS_HISTORY: TextKey = TextKey::new("taskbar.win_v_windows_history");
/// `{line}`: the config.ini line that locks a Windows key switch off.
pub const WIN_KEY_LOCKED: TemplateKey<1> = TemplateKey::new("taskbar.win_key_locked", ["line"]);
/// Start stayed closed rather than open without the keyboard (WK-3).
pub const WIN_KEY_NO_KEYBOARD: TextKey = TextKey::new("taskbar.win_key.no_keyboard");
/// Get started's way to the page, after the way back.
pub const TASKBAR_LATER: RowCopy = page_label(
    TextKey::new("settings.group.way_back"),
    TextKey::new("settings.row.taskbar_later.help"),
    TextKey::new("settings.row.taskbar_later.keywords"),
);
/// An import's preview: the takeover never travels.
pub const IMPORT_TAKEOVER: TextKey = TextKey::new("taskbar.import");
/// Reset all gave the Windows taskbar back: its Undo does not hide it again.
pub const RESET_ALL_TASKBAR_BACK: TextKey = TextKey::new("taskbar.back_reset_all");
/// The question Hexway's guardian asks when Hexway stopped responding while
/// it holds the taskbar's place, and its two buttons.
pub const HANG_QUESTION: TextKey = TextKey::new("taskbar.hang_question");
pub const HANG_END: TextKey = TextKey::new("taskbar.hang_end");
pub const HANG_WAIT: TextKey = TextKey::new("taskbar.hang_wait");
