//! The built-in actions the side panel offers by its own name, in the order
//! "+ Add" lists them, in Start and in Settings: Windows' places, then the
//! tools. The editors offer them all as a step's action.

/// The places Start's "+ Add" offers the side panel, in its order.
pub(in crate::app::state) const SIDE_PLACES: [&str; 9] = [
    "this_pc",
    "file_explorer",
    "user_folder",
    "downloads",
    "documents",
    "pictures",
    "music",
    "videos",
    "recycle_bin",
];

/// The tools Start's "+ Add" offers the side panel, in its order.
pub(in crate::app::state) const SIDE_TOOLS: [&str; 15] = [
    "control_panel",
    "terminal",
    "terminal_admin",
    "run_dialog",
    "settings",
    "task_manager",
    "show_desktop",
    "snip",
    "measure",
    "pick_colour",
    "lock",
    "calculator",
    "clipboard_history",
    "emoji_panel",
    "hexway_settings",
];

/// The built-in actions a side panel item can run, in the order the editors
/// offer them: the person's places, then the tools.
pub(in crate::app::state) const SIDE_BUILTINS: [&str; 25] = [
    "this_pc",
    "file_explorer",
    "user_folder",
    "downloads",
    "documents",
    "pictures",
    "music",
    "videos",
    "recycle_bin",
    "lock",
    "show_desktop",
    "snip",
    "measure",
    "pick_colour",
    "settings",
    "hexway_settings",
    "task_manager",
    "calculator",
    "clipboard_history",
    "emoji_panel",
    "run_dialog",
    "terminal",
    "terminal_admin",
    "control_panel",
    "hexway_config",
];
