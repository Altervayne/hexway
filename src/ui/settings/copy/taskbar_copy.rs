//! The words of the Windows taskbar page, reached from About: the switch
//! that replaces the Windows taskbar, what changes and what must be on the
//! bar first, Replace now and Not now, the trial's Keep and Bring it back,
//! the way back with its floor, and the lines the takeover says on the run
//! chip and the status line.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::{TemplateKey, TextKey};

pub const PAGE_TASKBAR: TextKey = TextKey::new("settings.page.taskbar");

const GROUP_TASKBAR: TextKey = TextKey::new("settings.group.taskbar");
const GROUP_TASKBAR_WAY_BACK: TextKey = TextKey::new("settings.group.taskbar_way_back");
const GROUP_TASKBAR_BACK: TextKey = TextKey::new("settings.group.taskbar_back");

// About's way to the page, and the page's way back.
pub const TASKBAR_PAGE: RowCopy = copy(
    TextKey::new("settings.group.windows_taskbar"),
    TextKey::new("settings.row.taskbar_page.label"),
    TextKey::new("settings.row.taskbar_page.help"),
    TextKey::new("settings.row.taskbar_page.keywords"),
);
pub const TASKBAR_PAGE_BUTTON: TextKey = TextKey::new("settings.button.taskbar_page");
pub const TASKBAR_BACK: RowCopy = copy(
    GROUP_TASKBAR_BACK,
    TextKey::new("settings.row.taskbar_back.label"),
    TextKey::new("settings.row.taskbar_back.help"),
    TextKey::new("settings.row.taskbar_back.keywords"),
);

// The switch, and what its help says in each state.
pub const REPLACE_TASKBAR: RowCopy = copy(
    GROUP_TASKBAR,
    TextKey::new("settings.row.replace_taskbar.label"),
    TextKey::new("settings.row.replace_taskbar.help"),
    TextKey::new("settings.row.replace_taskbar.keywords"),
);
pub const REPLACE_FLOW: TextKey = TextKey::new("settings.row.replace_taskbar.flow");
pub const REPLACE_KEPT: TextKey = TextKey::new("taskbar.kept");
pub const REPLACE_TRIAL: TemplateKey<1> = TemplateKey::new("taskbar.trial", ["seconds"]);
pub const REPLACE_UPDATE_TRIAL: TemplateKey<1> = TemplateKey::new("taskbar.update_trial", ["seconds"]);
pub const REPLACE_UNAVAILABLE: TextKey = TextKey::new("settings.row.replace_taskbar.unavailable");
pub const REPLACE_LOCKED: TemplateKey<1> = TemplateKey::new("settings.row.replace_taskbar.locked", ["line"]);

// What changes, sentence by sentence.
pub const TASKBAR_CHANGES: RowCopy = copy(
    GROUP_TASKBAR,
    TextKey::new("settings.row.taskbar_changes.label"),
    TextKey::new("taskbar.change_hidden"),
    TextKey::new("settings.row.taskbar_changes.keywords"),
);
pub const CHANGE_HIDDEN: TextKey = TextKey::new("taskbar.change_hidden");
pub const CHANGE_ENDED: TextKey = TextKey::new("taskbar.change_ended");
pub const CHANGE_TRAY: TextKey = TextKey::new("taskbar.change_tray");
pub const CHANGE_START: TextKey = TextKey::new("taskbar.change_start");
pub const CHANGE_AUTO_HIDE: TextKey = TextKey::new("taskbar.change_auto_hide");
pub const CHANGE_MISSING: TextKey = TextKey::new("taskbar.change_missing");

// What must be on the main bar first.
pub const TASKBAR_CHECKLIST: RowCopy = copy(
    GROUP_TASKBAR,
    TextKey::new("taskbar.checklist"),
    TextKey::new("taskbar.checklist_ready"),
    TextKey::new("settings.row.taskbar_checklist.keywords"),
);
pub const CHECKLIST_MISSING: TextKey = TextKey::new("taskbar.checklist_missing");
pub const ADD_THEM: TextKey = TextKey::new("taskbar.add_them");

// Replace now and Not now.
pub const REPLACE_NOW: RowCopy = copy(
    GROUP_TASKBAR,
    TextKey::new("settings.row.replace_now.label"),
    TextKey::new("settings.row.replace_now.help"),
    TextKey::new("settings.row.replace_now.keywords"),
);
pub const REPLACE_NOW_BUTTON: TextKey = TextKey::new("taskbar.replace_now");
pub const NOT_NOW: RowCopy = copy(
    GROUP_TASKBAR,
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

// The way back, and Windows' own taskbar settings.
pub const TASKBAR_WAY_BACK: RowCopy = copy(
    GROUP_TASKBAR_WAY_BACK,
    TextKey::new("settings.row.taskbar_way_back.label"),
    TextKey::new("taskbar.way_back"),
    TextKey::new("settings.row.taskbar_way_back.keywords"),
);
pub const TASKBAR_WAY_BACK_HELP: TextKey = TextKey::new("taskbar.way_back");
/// Get started's first line while Hexway holds the taskbar's place.
pub const WELCOME_REPLACING: TextKey = TextKey::new("taskbar.welcome");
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
/// `{line}`: the config.ini line that locks a Windows key switch off.
pub const WIN_KEY_LOCKED: TemplateKey<1> = TemplateKey::new("taskbar.win_key_locked", ["line"]);
/// Start stayed closed rather than open without the keyboard (WK-3).
pub const WIN_KEY_NO_KEYBOARD: TextKey = TextKey::new("taskbar.win_key.no_keyboard");
/// Get started's way to the page, after the way back.
pub const TASKBAR_LATER: RowCopy = copy(
    TextKey::new("settings.group.way_back"),
    TextKey::new("settings.row.taskbar_later.label"),
    TextKey::new("settings.row.taskbar_later.help"),
    TextKey::new("settings.row.taskbar_later.keywords"),
);
/// An import's preview: the takeover never travels.
pub const IMPORT_TAKEOVER: TextKey = TextKey::new("taskbar.import");
/// Reset all gave the Windows taskbar back: its Undo does not hide it again.
pub const RESET_ALL_TASKBAR_BACK: TextKey = TextKey::new("taskbar.back_reset_all");
