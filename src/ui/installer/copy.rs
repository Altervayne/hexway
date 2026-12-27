//! Every word the installer's window shows, as catalog keys.

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};

pub(in crate::ui) const SETUP_WINDOW: TextKey = TextKey::new("installer.setup_window");
pub(in crate::ui) const UNINSTALLER_WINDOW: TextKey = TextKey::new("installer.uninstaller_window");
pub(in crate::ui) const MEGABYTES: TemplateKey<1> = TemplateKey::new("installer.megabytes", ["value"]);
pub(in crate::ui) const CONFIRM_KEEP: TemplateKey<1> = TemplateKey::new("installer.confirm_keep", ["verb"]);
pub(in crate::ui) const CONFIRM_NO: TextKey = TextKey::new("common.confirm_no");
pub(in crate::ui) const NO_CANCEL: TextKey = TextKey::new("installer.no_cancel");

// Buttons.
pub(in crate::ui) const INSTALL: TextKey = TextKey::new("installer.button.install");
pub(in crate::ui) const CANCEL: TextKey = TextKey::new("common.cancel");
pub(in crate::ui) const FINISH: TextKey = TextKey::new("installer.button.finish");
pub(in crate::ui) const CLOSE: TextKey = TextKey::new("installer.button.close");
pub(in crate::ui) const TRY_AGAIN: TextKey = TextKey::new("installer.button.try_again");
pub(in crate::ui) const END_HEXWAY: TextKey = TextKey::new("installer.button.end_hexway");
pub(in crate::ui) const UPDATE: TextKey = TextKey::new("installer.button.update");
pub(in crate::ui) const REPAIR: TextKey = TextKey::new("installer.button.repair");
pub(in crate::ui) const UNINSTALL: TextKey = TextKey::new("installer.button.uninstall");
pub(in crate::ui) const OPEN_DOWNLOAD_PAGE: TextKey = TextKey::new("installer.button.open_download_page");
pub(in crate::ui) const OPEN_FOLDER: TextKey = TextKey::new("installer.button.open_folder");
pub(in crate::ui) const OPEN_TASKBAR_SETTINGS: TextKey = TextKey::new("installer.button.open_taskbar_settings");
pub(in crate::ui) const INSTALL_AGAIN: TextKey = TextKey::new("installer.button.install_again");
pub(in crate::ui) const READ_LICENCE: TextKey = TextKey::new("installer.button.read_licence");

// The first pages.
pub(in crate::ui) const INSTALL_TITLE: TemplateKey<1> = TemplateKey::new("installer.install.title", ["version"]);
pub(in crate::ui) const INSTALL_WHAT: TextKey = TextKey::new("installer.install.what");
pub(in crate::ui) const INSTALL_PROMISE: TextKey = TextKey::new("installer.install.promise");
pub(in crate::ui) const INSTALL_WHERE: TemplateKey<2> = TemplateKey::new("installer.install.where", ["folder", "size"]);
pub(in crate::ui) const LOOK_FOR_UPDATES: TextKey = TextKey::new("installer.install.look_for_updates");
pub(in crate::ui) const LOOK_FOR_UPDATES_ON: TextKey = TextKey::new("installer.install.look_for_updates_on");
pub(in crate::ui) const LOOK_FOR_UPDATES_OFF: TextKey = TextKey::new("installer.install.look_for_updates_off");
pub(in crate::ui) const INSTALL_ADDS: TextKey = TextKey::new("installer.install.adds");
pub(in crate::ui) const LICENCE: TextKey = TextKey::new("installer.install.licence");
pub(in crate::ui) const START_MENU: TextKey = TextKey::new("installer.install.start_menu");
pub(in crate::ui) const DESKTOP: TextKey = TextKey::new("installer.install.desktop");
pub(in crate::ui) const START_MENU_OFF: TextKey = TextKey::new("installer.install.start_menu_off");
pub(in crate::ui) const NO_WAY_IN: TextKey = TextKey::new("installer.install.no_way_in");

// The install folder.
pub(in crate::ui) const FOLDER_CHANGE: TextKey = TextKey::new("installer.folder.change");
pub(in crate::ui) const FOLDER_DEFAULT: TextKey = TextKey::new("installer.folder.default");
pub(in crate::ui) const PICKER_TITLE: TextKey = TextKey::new("installer.folder.picker_title");
pub(in crate::ui) const FOLDER_NETWORK: TextKey = TextKey::new("installer.folder.network");
pub(in crate::ui) const FOLDER_REMOVABLE: TextKey = TextKey::new("installer.folder.removable");
pub(in crate::ui) const FOLDER_HARD_LINKS: TextKey = TextKey::new("installer.folder.hard_links");
pub(in crate::ui) const FOLDER_ADMINISTRATOR: TextKey = TextKey::new("installer.folder.administrator");
pub(in crate::ui) const FOLDER_SHARED: TextKey = TextKey::new("installer.folder.shared");
pub(in crate::ui) const FOLDER_MADE_ELSEWHERE: TextKey = TextKey::new("installer.folder.made_elsewhere");
pub(in crate::ui) const FOLDER_BAD_NAME: TextKey = TextKey::new("installer.folder.bad_name");
pub(in crate::ui) const FOLDER_CANNOT_REACH: TextKey = TextKey::new("installer.folder.cannot_reach");
pub(in crate::ui) const FOLDER_SETTINGS: TextKey = TextKey::new("installer.folder.settings");
pub(in crate::ui) const FOLDER_ROAMS: TextKey = TextKey::new("installer.folder.roams");
pub(in crate::ui) const FOLDER_LOW_RIGHTS: TextKey = TextKey::new("installer.folder.low_rights");
pub(in crate::ui) const FOLDER_TEMP: TextKey = TextKey::new("installer.folder.temp");
pub(in crate::ui) const FOLDER_ONEDRIVE: TextKey = TextKey::new("installer.folder.onedrive");
pub(in crate::ui) const FOLDER_OWN_FILES: TextKey = TextKey::new("installer.folder.own_files");
pub(in crate::ui) const FOLDER_OTHER_PROGRAM: TextKey = TextKey::new("installer.folder.other_program");
pub(in crate::ui) const FOLDER_OTHER_ACCOUNT: TextKey = TextKey::new("installer.folder.other_account");
pub(in crate::ui) const FOLDER_NOT_WRITABLE: TextKey = TextKey::new("installer.folder.not_writable");
pub(in crate::ui) const FOLDER_NOT_EMPTY: TemplateKey<1> = TemplateKey::new("installer.folder.not_empty", ["folder"]);
pub(in crate::ui) const FOLDER_LINK: TextKey = TextKey::new("installer.folder.link");
pub(in crate::ui) const FOLDER_TOO_LONG: TextKey = TextKey::new("installer.folder.too_long");
pub(in crate::ui) const UNREACHABLE_TITLE: TextKey = TextKey::new("installer.unreachable.title");
pub(in crate::ui) const UNREACHABLE_LINE: TemplateKey<1> = TemplateKey::new("installer.unreachable.line", ["folder"]);
pub(in crate::ui) const START_WITH_WINDOWS: TextKey = TextKey::new("settings.row.start_with_windows.label");
pub(in crate::ui) const START_WITH_WINDOWS_HELP: TextKey = TextKey::new("settings.row.start_with_windows.help");
pub(in crate::ui) const UPDATE_TITLE: TemplateKey<1> = TemplateKey::new("installer.update.title", ["version"]);
pub(in crate::ui) const UPDATE_INSTALLED: TemplateKey<1> = TemplateKey::new("installer.update.installed", ["installed"]);
pub(in crate::ui) const UPDATE_TITLE_BUILD: TemplateKey<1> = TemplateKey::new("installer.update.title_build", ["version"]);
pub(in crate::ui) const UPDATE_INSTALLED_BUILD: TemplateKey<1> =
    TemplateKey::new("installer.update.installed_build", ["installed"]);
pub(in crate::ui) const UPDATE_SETTINGS: TextKey = TextKey::new("installer.update.settings");
pub(in crate::ui) const UPDATE_RUNNING: TextKey = TextKey::new("installer.update.running");
pub(in crate::ui) const UPDATE_HOLDING: TextKey = TextKey::new("installer.update.holding");
pub(in crate::ui) const BUSY_RECORDING: TextKey = TextKey::new("installer.update.recording");
pub(in crate::ui) const BUSY_UNSAVED_EDIT: TextKey = TextKey::new("installer.update.unsaved_edit");
pub(in crate::ui) const BUSY_ROUTINE: TextKey = TextKey::new("settings.help.quit_routine_running");
pub(in crate::ui) const BUSY_TRIAL: TextKey = TextKey::new("installer.update.trial");
pub(in crate::ui) const BUSY_KEEP_OR_REVERT: TextKey = TextKey::new("installer.update.keep_or_revert");
pub(in crate::ui) const BUSY_BLUETOOTH: TextKey = TextKey::new("installer.update.bluetooth");
pub(in crate::ui) const OTHER_FOLDER: TemplateKey<1> = TemplateKey::new("installer.update.other_folder", ["folder"]);
pub(in crate::ui) const RUN_REPOINTED: TextKey = TextKey::new("installer.update.run_repointed");
pub(in crate::ui) const REPAIR_TITLE: TemplateKey<1> = TemplateKey::new("installer.repair.title", ["version"]);
pub(in crate::ui) const REPAIR_HELP: TextKey = TextKey::new("installer.repair.help");
pub(in crate::ui) const OLDER_TITLE: TextKey = TextKey::new("installer.older.title");
pub(in crate::ui) const OLDER_VERSIONS: TemplateKey<2> =
    TemplateKey::new("installer.older.versions", ["installed", "version"]);
pub(in crate::ui) const OLDER_SCHEMA: TextKey = TextKey::new("installer.older.schema");
pub(in crate::ui) const OLDER_ANYWAY: TemplateKey<1> = TemplateKey::new("installer.older.anyway", ["version"]);

// The modules page.
pub(in crate::ui) const NEXT: TextKey = TextKey::new("installer.button.next");
pub(in crate::ui) const BACK: TextKey = TextKey::new("installer.button.back");
pub(in crate::ui) const TOOLS_CHANGE: TextKey = TextKey::new("installer.tools.change");
pub(in crate::ui) const TOOLS_TITLE: TextKey = TextKey::new("installer.tools.title");
pub(in crate::ui) const TOOLS_LEAD: TextKey = TextKey::new("installer.tools.lead");
pub(in crate::ui) const TOOLS_LEAD_FIRST: TextKey = TextKey::new("installer.tools.lead_first");
pub(in crate::ui) const TOOLS_LEAD_NEW: TemplateKey<1> = TemplateKey::new("installer.tools.lead_new", ["modules"]);
pub(in crate::ui) const TOOLS_LEAD_CHANGE: TextKey = TextKey::new("installer.tools.lead_change");
pub(in crate::ui) const TOOLS_HEXPICK: TextKey = TextKey::new("installer.tools.hexpick");
pub(in crate::ui) const TOOLS_HEXSNAP: TextKey = TextKey::new("installer.tools.hexsnap");
pub(in crate::ui) const TOOLS_HEXSPAN: TextKey = TextKey::new("installer.tools.hexspan");
pub(in crate::ui) const TOOLS_HEXBOARD: TextKey = TextKey::new("installer.tools.hexboard");
pub(in crate::ui) const TOOLS_USED_HERE: TextKey = TextKey::new("installer.tools.used_here");
pub(in crate::ui) const TOOLS_REMOVES: TemplateKey<1> = TemplateKey::new("installer.tools.removes", ["module"]);
pub(in crate::ui) const TOOLS_STOPS_KEEPING: TextKey = TextKey::new("installer.tools.stops_keeping");
pub(in crate::ui) const TOOLS_HISTORY_STAYS: TextKey = TextKey::new("installer.tools.history_stays");
pub(in crate::ui) const TOOLS_HISTORY_GOES: TextKey = TextKey::new("installer.tools.history_goes");
pub(in crate::ui) const TOOLS_ASKS_AGAIN: TemplateKey<1> = TemplateKey::new("installer.tools.asks_again", ["module"]);
pub(in crate::ui) const TOOLS_DELETE_HISTORY: TextKey = TextKey::new("installer.tools.delete_history");
pub(in crate::ui) const TOOLS_DELETE_HISTORY_HELP: TextKey = TextKey::new("installer.tools.delete_history_help");
pub(in crate::ui) const TOOLS_LATER: TextKey = TextKey::new("installer.tools.later");

// The confirms.
pub(in crate::ui) const CANCEL_INSTALL: TextKey = TextKey::new("installer.confirm.cancel_install");
pub(in crate::ui) const CANCEL_UPDATE: TemplateKey<1> = TemplateKey::new("installer.confirm.cancel_update", ["installed"]);
pub(in crate::ui) const CANCEL_REPAIR: TextKey = TextKey::new("installer.confirm.cancel_repair");
pub(in crate::ui) const STOP: TextKey = TextKey::new("installer.confirm.stop");
pub(in crate::ui) const KEEP_INSTALLING: TextKey = TextKey::new("installer.confirm.keep_installing");
pub(in crate::ui) const KEEP_UPDATING: TextKey = TextKey::new("installer.confirm.keep_updating");
pub(in crate::ui) const KEEP_REPAIRING: TextKey = TextKey::new("installer.confirm.keep_repairing");
pub(in crate::ui) const OLDER_QUESTION: TemplateKey<1> = TemplateKey::new("installer.confirm.older", ["version"]);
pub(in crate::ui) const OLDER_VERB: TemplateKey<1> = TemplateKey::new("installer.confirm.older_verb", ["version"]);
pub(in crate::ui) const END_QUESTION: TextKey = TextKey::new("installer.confirm.end");
pub(in crate::ui) const END_BLUETOOTH_QUESTION: TextKey = TextKey::new("installer.confirm.end_bluetooth");
pub(in crate::ui) const REMOVE_QUESTION: TextKey = TextKey::new("installer.confirm.remove");
pub(in crate::ui) const REMOVE_VERB: TextKey = TextKey::new("installer.confirm.remove_verb");
pub(in crate::ui) const KEEP_SETTINGS: TextKey = TextKey::new("installer.confirm.keep_settings");

// Progress.
pub(in crate::ui) const PROGRESS_INSTALL: TextKey = TextKey::new("installer.progress.install");
pub(in crate::ui) const PROGRESS_UPDATE: TextKey = TextKey::new("installer.progress.update");
pub(in crate::ui) const PROGRESS_REPAIR: TextKey = TextKey::new("installer.progress.repair");
pub(in crate::ui) const PROGRESS_UNINSTALL: TextKey = TextKey::new("installer.progress.uninstall");
pub(in crate::ui) const PROGRESS_TASKBAR: TextKey = TextKey::new("installer.progress.taskbar");
pub(in crate::ui) const STEP_CHECK: TextKey = TextKey::new("installer.step.check");
pub(in crate::ui) const STEP_COPY: TextKey = TextKey::new("installer.step.copy");
pub(in crate::ui) const STEP_CLOSE: TextKey = TextKey::new("installer.step.close");
pub(in crate::ui) const STEP_SHORTCUTS: TextKey = TextKey::new("installer.step.shortcuts");
pub(in crate::ui) const STEP_SHORTCUTS_REPAIR: TextKey = TextKey::new("installer.step.shortcuts_repair");
pub(in crate::ui) const STEP_FINISHING: TextKey = TextKey::new("installer.step.finishing");
pub(in crate::ui) const STEP_REOPEN: TextKey = TextKey::new("installer.step.reopen");
pub(in crate::ui) const STEP_TASKBAR_BACK: TextKey = TextKey::new("installer.step.taskbar_back");
pub(in crate::ui) const STEP_REMOVE: TextKey = TextKey::new("installer.step.remove");
pub(in crate::ui) const STEP_RECYCLE: TextKey = TextKey::new("installer.step.recycle");

// The end of a Setup run.
pub(in crate::ui) const FINISH_INSTALLED: TextKey = TextKey::new("installer.finish.installed");
pub(in crate::ui) const FINISH_OPENS: TextKey = TextKey::new("installer.finish.opens");
pub(in crate::ui) const FINISH_SETTINGS_FOUND: TextKey = TextKey::new("installer.finish.settings_found");
pub(in crate::ui) const FINISH_INSTALLED_VERSION: TemplateKey<1> =
    TemplateKey::new("installer.finish.installed_version", ["version"]);
pub(in crate::ui) const FINISH_OPEN_NOW: TextKey = TextKey::new("installer.finish.open_now");
pub(in crate::ui) const FINISH_UPDATED: TemplateKey<1> = TemplateKey::new("installer.finish.updated", ["version"]);
pub(in crate::ui) const FINISH_UPDATED_BUILD: TemplateKey<1> =
    TemplateKey::new("installer.finish.updated_build", ["version"]);
pub(in crate::ui) const FINISH_RUNNING_AGAIN: TextKey = TextKey::new("installer.finish.running_again");
pub(in crate::ui) const FINISH_REPAIRED: TextKey = TextKey::new("installer.finish.repaired");
pub(in crate::ui) const FINISH_AFTER_END: TextKey = TextKey::new("installer.finish.after_end");
pub(in crate::ui) const START_MENU_BLOCKED: TextKey = TextKey::new("installer.finish.start_menu_blocked");
pub(in crate::ui) const DESKTOP_BLOCKED: TextKey = TextKey::new("installer.finish.desktop_blocked");
pub(in crate::ui) const START_MENU_MISSING: TextKey = TextKey::new("installer.finish.start_menu_missing");
pub(in crate::ui) const DESKTOP_MISSING: TextKey = TextKey::new("installer.finish.desktop_missing");
pub(in crate::ui) const HEXBOARD_NOT_ADDED: TextKey = TextKey::new("installer.finish.hexboard_not_added");
pub(in crate::ui) const HEXBOARD_LEFT_OUT: TextKey = TextKey::new("installer.finish.hexboard_left_out");
pub(in crate::ui) const HISTORY_LEFT: TextKey = TextKey::new("installer.finish.history_left");
pub(in crate::ui) const HISTORY_LINKED: TextKey = TextKey::new("installer.finish.history_linked");

// Failures.
pub(in crate::ui) const STOPPED_TITLE: TextKey = TextKey::new("installer.failure.stopped_title");
pub(in crate::ui) const DAMAGED: TextKey = TextKey::new("installer.failure.damaged");
pub(in crate::ui) const NOTHING_INSTALLED: TextKey = TextKey::new("installer.failure.nothing_installed");
pub(in crate::ui) const SPACE: TemplateKey<3> = TemplateKey::new("installer.failure.space", ["size", "drive", "free"]);
pub(in crate::ui) const ELEVATED: TextKey = TextKey::new("installer.failure.elevated");
pub(in crate::ui) const DISK_FILLED: TextKey = TextKey::new("installer.failure.disk_filled");
pub(in crate::ui) const STILL_WORKS: TemplateKey<1> = TemplateKey::new("installer.failure.still_works", ["installed"]);
pub(in crate::ui) const NOT_RESPONDING: TextKey = TextKey::new("installer.failure.not_responding");
pub(in crate::ui) const STILL_RUNNING: TemplateKey<1> =
    TemplateKey::new("installer.failure.still_running", ["installed"]);
pub(in crate::ui) const NOTHING_REMOVED: TemplateKey<1> =
    TemplateKey::new("installer.failure.nothing_removed", ["installed"]);
pub(in crate::ui) const TASKBAR_BUSY: TextKey = TextKey::new("installer.failure.taskbar_busy");
pub(in crate::ui) const TASKBAR_BUSY_AGAIN: TextKey = TextKey::new("installer.failure.taskbar_busy_again");
pub(in crate::ui) const TASKBAR_BUSY_LAST: TextKey = TextKey::new("installer.failure.taskbar_busy_last");
pub(in crate::ui) const TASKBAR_UNCHECKED: TextKey = TextKey::new("installer.failure.taskbar_unchecked");
pub(in crate::ui) const TASKBAR_STILL_UNCHECKED: TextKey = TextKey::new("installer.failure.taskbar_still_unchecked");
pub(in crate::ui) const TASKBAR_UNCHECKED_LAST: TextKey = TextKey::new("installer.failure.taskbar_unchecked_last");
pub(in crate::ui) const SAVE_POINT: TextKey = TextKey::new("installer.failure.save_point");
pub(in crate::ui) const REOPENED: TemplateKey<1> = TemplateKey::new("installer.failure.reopened", ["installed"]);
pub(in crate::ui) const IN_USE: TextKey = TextKey::new("installer.failure.in_use");
pub(in crate::ui) const UPDATE_KEPT: TemplateKey<1> = TemplateKey::new("installer.failure.update_kept", ["installed"]);
pub(in crate::ui) const NOT_OPENED: TemplateKey<1> = TemplateKey::new("installer.failure.not_opened", ["reason"]);
pub(in crate::ui) const REASON_BLOCKED: TextKey = TextKey::new("installer.failure.reason_blocked");
pub(in crate::ui) const REASON_REMOVED: TextKey = TextKey::new("installer.failure.reason_removed");
pub(in crate::ui) const BREAKAWAY_FRESH: TextKey = TextKey::new("installer.failure.breakaway_fresh");
pub(in crate::ui) const BREAKAWAY_UPDATE: TextKey = TextKey::new("installer.failure.breakaway_update");
pub(in crate::ui) const BREAKAWAY_FRESH_FOLDER: TextKey = TextKey::new("installer.failure.breakaway_fresh_folder");
pub(in crate::ui) const BREAKAWAY_UPDATE_FOLDER: TextKey = TextKey::new("installer.failure.breakaway_update_folder");
pub(in crate::ui) const UNFINISHED: TextKey = TextKey::new("installer.failure.unfinished");
pub(in crate::ui) const OTHER: TextKey = TextKey::new("installer.failure.other");
pub(in crate::ui) const UNINSTALL_OTHER: TextKey = TextKey::new("installer.failure.uninstall_other");

// The uninstaller.
pub(in crate::ui) const UNINSTALL_TITLE: TextKey = TextKey::new("installer.uninstall.title");
pub(in crate::ui) const REMOVES: TextKey = TextKey::new("installer.uninstall.removes");
pub(in crate::ui) const REMOVES_SHORT: TextKey = TextKey::new("installer.uninstall.removes_short");
pub(in crate::ui) const REMOVES_SIGN_IN: TextKey = TextKey::new("installer.uninstall.removes_sign_in");
pub(in crate::ui) const REMOVES_PROGRAM: TextKey = TextKey::new("installer.uninstall.removes_program");
pub(in crate::ui) const TASKBAR_COMES_BACK: TextKey = TextKey::new("taskbar.quit");
pub(in crate::ui) const UNINSTALL_RUNNING: TextKey = TextKey::new("installer.uninstall.running");
pub(in crate::ui) const KEEPS: TextKey = TextKey::new("installer.uninstall.keeps");
pub(in crate::ui) const REMOVE_SETTINGS: TextKey = TextKey::new("installer.uninstall.remove_settings");
pub(in crate::ui) const REMOVE_SETTINGS_HELP: TextKey = TextKey::new("installer.uninstall.remove_settings_help_tools");
pub(in crate::ui) const REMOVE_SETTINGS_HELP_HISTORY: TextKey = TextKey::new("installer.uninstall.remove_settings_help_history");
/// That the copies Hexway made for its shelf go too, when there are any.
pub(in crate::ui) const REMOVE_COPIES: TextKey = TextKey::new("installer.uninstall.remove_copies");
pub(in crate::ui) const SHEET_TITLE: TextKey = TextKey::new("installer.uninstall.sheet_title");
pub(in crate::ui) const SHEET_GOES_LEAD: TextKey = TextKey::new("installer.uninstall.sheet_goes_lead");
pub(in crate::ui) const SHEET_GOES: TextKey = TextKey::new("installer.uninstall.sheet_goes");
pub(in crate::ui) const SHEET_FOLDERS: TextKey = TextKey::new("installer.uninstall.sheet_folders_whole");
pub(in crate::ui) const SHEET_EXPORTS: TextKey = TextKey::new("installer.uninstall.sheet_exports");
pub(in crate::ui) const SHEET_NEVER: TextKey = TextKey::new("installer.uninstall.sheet_never");
pub(in crate::ui) const DONE: TextKey = TextKey::new("installer.uninstall.done");
pub(in crate::ui) const TASKBAR_IS_BACK: TextKey = TextKey::new("taskbar.back");
pub(in crate::ui) const DONE_KEPT: TextKey = TextKey::new("installer.uninstall.done_kept");
pub(in crate::ui) const DONE_RECYCLED: TextKey = TextKey::new("installer.uninstall.done_recycled");
pub(in crate::ui) const DONE_NOT_RECYCLED: TextKey = TextKey::new("installer.uninstall.done_not_recycled");
pub(in crate::ui) const DONE_AUTO_HIDE: TextKey = TextKey::new("installer.uninstall.done_auto_hide");
pub(in crate::ui) const DONE_FOLDER_STAYS: TextKey = TextKey::new("installer.uninstall.done_folder_stays");
pub(in crate::ui) const DONE_OTHER_SIGN_IN: TextKey = TextKey::new("installer.uninstall.done_other_sign_in");
pub(in crate::ui) const STILL_RECORDING: TextKey = TextKey::new("installer.uninstall.still_recording");
