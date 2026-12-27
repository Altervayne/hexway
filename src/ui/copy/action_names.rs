//! The quick actions as Start's results name them, in the order they rank
//! among equals: Hexway's own settings come before Windows'. An action that
//! ends the session asks its question first.

// -- Crate Imports --
use super::menu_names::HEXWAY_SETTINGS;
use crate::locale::{Catalog, TextKey, offered_languages};
use crate::ui::widget::QuickAction;

/// A quick action's name, the question it asks before it runs, and more
/// words results find it by.
pub struct QuickActionCopy {
    pub action: QuickAction,
    pub name: TextKey,
    pub question: Option<TextKey>,
    pub keywords: Option<TextKey>,
}

const fn named(action: QuickAction, name: TextKey) -> QuickActionCopy {
    QuickActionCopy {
        action,
        name,
        question: None,
        keywords: None,
    }
}

const fn found_by(action: QuickAction, name: TextKey, keywords: TextKey) -> QuickActionCopy {
    QuickActionCopy {
        action,
        name,
        question: None,
        keywords: Some(keywords),
    }
}

const fn asked(action: QuickAction, name: TextKey, question: TextKey) -> QuickActionCopy {
    QuickActionCopy {
        action,
        name,
        question: Some(question),
        keywords: None,
    }
}

pub const QUICK_ACTIONS: &[QuickActionCopy] = &[
    named(QuickAction::OpenHexwaySettings, HEXWAY_SETTINGS),
    named(QuickAction::Lock, TextKey::new("action.lock")),
    named(QuickAction::SwitchUser, TextKey::new("action.switch_user")),
    named(
        QuickAction::ShowDesktop,
        TextKey::new("action.show_desktop"),
    ),
    named(QuickAction::Snip, TextKey::new("action.snip")),
    found_by(
        QuickAction::SnipRegion,
        TextKey::new("action.snip_region"),
        TextKey::new("action.snip_region_keywords"),
    ),
    found_by(
        QuickAction::SnipWindow,
        TextKey::new("action.snip_window"),
        TextKey::new("action.snip_window_keywords"),
    ),
    found_by(
        QuickAction::SnipScreen,
        TextKey::new("action.snip_screen"),
        TextKey::new("action.snip_screen_keywords"),
    ),
    found_by(
        QuickAction::SnipAllScreens,
        TextKey::new("action.snip_all_screens"),
        TextKey::new("action.snip_all_screens_keywords"),
    ),
    found_by(
        QuickAction::SnipText,
        TextKey::new("action.snip_text"),
        TextKey::new("action.snip_text_keywords"),
    ),
    found_by(
        QuickAction::SnipVideo,
        TextKey::new("action.snip_video"),
        TextKey::new("action.snip_video_keywords"),
    ),
    found_by(
        QuickAction::PickColour,
        TextKey::new("action.pick_colour"),
        TextKey::new("action.pick_colour_keywords"),
    ),
    // Before the colour history, so the shorter name wins a tie on the word.
    found_by(
        QuickAction::ModuleHistory,
        TextKey::new("action.module_history"),
        TextKey::new("action.module_history_keywords"),
    ),
    found_by(
        QuickAction::ColourHistory,
        TextKey::new("action.colour_history"),
        TextKey::new("action.colour_history_keywords"),
    ),
    found_by(
        QuickAction::Converter,
        TextKey::new("action.converter"),
        TextKey::new("action.converter_keywords"),
    ),
    found_by(
        QuickAction::Measure,
        TextKey::new("action.measure"),
        TextKey::new("action.measure_keywords"),
    ),
    named(
        QuickAction::OpenSettings,
        TextKey::new("action.windows_settings"),
    ),
    named(
        QuickAction::OpenHexwayConfig,
        TextKey::new("action.config_file"),
    ),
    named(
        QuickAction::ClipboardHistory,
        TextKey::new("action.clipboard_history"),
    ),
    named(QuickAction::EmojiPanel, TextKey::new("action.emoji_panel")),
    named(QuickAction::RecycleBin, TextKey::new("action.recycle_bin")),
    named(QuickAction::RunDialog, TextKey::new("action.run_dialog")),
    found_by(
        QuickAction::Terminal,
        TextKey::new("action.terminal"),
        TextKey::new("action.terminal_keywords"),
    ),
    found_by(
        QuickAction::TerminalAdmin,
        TextKey::new("action.terminal_admin"),
        TextKey::new("action.terminal_admin_keywords"),
    ),
    found_by(
        QuickAction::ControlPanel,
        TextKey::new("action.control_panel"),
        TextKey::new("action.control_panel_keywords"),
    ),
    named(QuickAction::TrayIcons, TextKey::new("action.tray_icons")),
    asked(
        QuickAction::SignOut,
        TextKey::new("action.sign_out"),
        TextKey::new("action.sign_out_question"),
    ),
    asked(
        QuickAction::Restart,
        TextKey::new("action.restart"),
        TextKey::new("action.restart_question"),
    ),
    asked(
        QuickAction::ShutDown,
        TextKey::new("action.shut_down"),
        TextKey::new("action.shut_down_question"),
    ),
];

/// The words that put the converter first when a query equals one, in every
/// language, `catalog`'s own first. Other words only find it.
const CONVERTER_FIRST: TextKey = TextKey::new("action.converter_first");

/// The words `copy`'s action is also found by, in `catalog`'s language. The
/// converter is found by its words in every language.
pub fn found_by_words(copy: &QuickActionCopy, catalog: &Catalog) -> String {
    let Some(key) = copy.keywords else {
        return String::new();
    };
    if copy.action != QuickAction::Converter {
        return catalog.text(key).to_owned();
    }
    every_language(catalog, key).join(", ")
}

/// The converter's first words, in every language, as written.
pub fn converter_first_words(catalog: &Catalog) -> Vec<String> {
    every_language(catalog, CONVERTER_FIRST)
        .iter()
        .flat_map(|list| list.split(','))
        .map(|word| word.trim().to_owned())
        .collect()
}

/// `key`'s text in `catalog`'s language, then in each other bundled one.
fn every_language(catalog: &Catalog, key: TextKey) -> Vec<String> {
    let others = offered_languages()
        .filter(|tag| *tag != catalog.tag())
        .filter_map(Catalog::bundled)
        .map(|other| other.text(key).to_owned());
    std::iter::once(catalog.text(key).to_owned()).chain(others).collect()
}

/// The results whose names follow a state: Quiet mode on or off, a focus
/// session to start or end, the Windows taskbar to replace or bring back.
pub const QUIET_TURN_ON_ACTION: TextKey = TextKey::new("action.quiet_on");
pub const QUIET_TURN_OFF_ACTION: TextKey = TextKey::new("action.quiet_off");
pub const FOCUS_START_ACTION: TextKey = TextKey::new("action.focus_start");
pub const FOCUS_END_ACTION: TextKey = TextKey::new("action.focus_end");
pub const REPLACE_TASKBAR_ACTION: TextKey = TextKey::new("action.replace_taskbar");
/// The clipboard history while it records and while it is paused, and what
/// the line under "Clipboard history" says while nothing is kept: until the
/// person has answered its welcome, and after a no.
pub const PAUSE_CLIPBOARD_ACTION: TextKey = TextKey::new("action.pause_clipboard");
pub const RESUME_CLIPBOARD_ACTION: TextKey = TextKey::new("action.resume_clipboard");
pub const CLIPBOARD_WELCOME_NOTE: TextKey = TextKey::new("action.clipboard_welcome_note");
pub const CLIPBOARD_OFF_NOTE: TextKey = TextKey::new("action.clipboard_off_note");
pub const BRING_BACK_TASKBAR_ACTION: TextKey = TextKey::new("action.bring_back_taskbar");

/// A built-in action's name on the side panel or a tile, by its `builtin:`
/// token. Shorter than its name in results where the panel needs it.
pub fn builtin_name(token: &str) -> Option<TextKey> {
    Some(match token {
        "lock" => TextKey::new("builtin.lock"),
        "show_desktop" => TextKey::new("builtin.show_desktop"),
        "snip" => TextKey::new("builtin.snip"),
        "snip_region" => TextKey::new("builtin.snip_region"),
        "snip_window" => TextKey::new("builtin.snip_window"),
        "snip_screen" => TextKey::new("builtin.snip_screen"),
        "snip_all_screens" => TextKey::new("builtin.snip_all_screens"),
        "snip_text" => TextKey::new("builtin.snip_text"),
        "snip_video" => TextKey::new("builtin.snip_video"),
        "measure" => TextKey::new("builtin.measure"),
        "pick_colour" => TextKey::new("builtin.pick_colour"),
        "settings" => TextKey::new("builtin.settings"),
        "hexway_config" => TextKey::new("builtin.hexway_config"),
        "hexway_settings" => TextKey::new("builtin.hexway_settings"),
        "sign_out" => TextKey::new("builtin.sign_out"),
        "restart" => TextKey::new("builtin.restart"),
        "shut_down" => TextKey::new("builtin.shut_down"),
        "task_manager" => TextKey::new("builtin.task_manager"),
        "file_explorer" => TextKey::new("builtin.file_explorer"),
        "calculator" => TextKey::new("builtin.calculator"),
        "clipboard_history" => TextKey::new("builtin.clipboard_history"),
        "emoji_panel" => TextKey::new("builtin.emoji_panel"),
        "recycle_bin" => TextKey::new("builtin.recycle_bin"),
        "run_dialog" => TextKey::new("builtin.run_dialog"),
        "terminal" => TextKey::new("builtin.terminal"),
        "terminal_admin" => TextKey::new("builtin.terminal_admin"),
        "control_panel" => TextKey::new("builtin.control_panel"),
        "user_folder" => TextKey::new("builtin.user_folder"),
        "downloads" => TextKey::new("builtin.downloads"),
        "documents" => TextKey::new("builtin.documents"),
        "pictures" => TextKey::new("builtin.pictures"),
        "music" => TextKey::new("builtin.music"),
        "videos" => TextKey::new("builtin.videos"),
        "this_pc" => TextKey::new("builtin.this_pc"),
        _ => return None,
    })
}
