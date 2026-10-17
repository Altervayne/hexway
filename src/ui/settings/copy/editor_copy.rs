//! The words of the Commands and routines page: its list, the routine and
//! quick command editors' rows, their choices and buttons, what a step says
//! of itself, the history's steps and the refusals.

// -- Crate Imports --
use super::row_copy::RowCopy;
use crate::locale::{TemplateKey, TextKey};

pub const PAGE_COMMANDS: TextKey = TextKey::new("settings.page.commands");
pub const GROUP_ITEMS: TextKey = TextKey::new("editor.group.items");
pub const GROUP_ROUTINE: TextKey = TextKey::new("editor.group.routine");
pub const GROUP_STEPS: TextKey = TextKey::new("editor.group.steps");
pub const GROUP_LAYOUT: TextKey = TextKey::new("editor.group.layout");
pub const GROUP_COMMAND: TextKey = TextKey::new("editor.group.command");
const KEYWORDS: TextKey = TextKey::new("editor.keywords");

/// A row's words in the editors: its group, label and help.
const fn words(group: TextKey, label: TextKey, help: Option<TextKey>) -> RowCopy {
    RowCopy {
        group,
        label: Some(label),
        help,
        keywords: KEYWORDS,
        step: None,
        detail: None,
    }
}

/// A row whose label is a name the model gives: an item, a step.
pub const NAMED_ITEM: RowCopy = RowCopy {
    group: GROUP_ITEMS,
    label: None,
    help: None,
    keywords: KEYWORDS,
    step: None,
    detail: None,
};
pub const NAMED_STEP: RowCopy = RowCopy {
    group: GROUP_STEPS,
    ..NAMED_ITEM
};

pub const NEW_ROUTINE: RowCopy = RowCopy {
    keywords: TextKey::new("editor.row.new_routine.keywords"),
    ..words(
        GROUP_ITEMS,
        TextKey::new("editor.row.new_routine.label"),
        Some(TextKey::new("editor.row.new_routine.help")),
    )
};
pub const NEW_COMMAND: RowCopy = RowCopy {
    keywords: TextKey::new("editor.row.new_command.keywords"),
    ..words(
        GROUP_ITEMS,
        TextKey::new("editor.row.new_command.label"),
        Some(TextKey::new("editor.row.new_command.help")),
    )
};
pub const NEW_ROUTINE_BUTTON: TextKey = TextKey::new("editor.button.new_routine");
pub const NEW_COMMAND_BUTTON: TextKey = TextKey::new("editor.button.new_command");
pub const EDIT_BUTTON: TextKey = TextKey::new("editor.button.edit");

pub const NAME: RowCopy = words(GROUP_ROUTINE, TextKey::new("editor.row.name.label"), None);
pub const COMMAND_NAME: RowCopy = words(GROUP_COMMAND, TextKey::new("editor.row.name.label"), None);
pub const ROUTINE_HOTKEY: RowCopy = words(
    GROUP_ROUTINE,
    TextKey::new("editor.row.hotkey.label"),
    Some(TextKey::new("editor.row.hotkey.help")),
);
pub const TEST_RUN: RowCopy = words(
    GROUP_ROUTINE,
    TextKey::new("editor.row.test_run.label"),
    Some(TextKey::new("editor.row.test_run.help")),
);
pub const TEST_COMMAND: RowCopy = words(
    GROUP_COMMAND,
    TextKey::new("editor.row.test.label"),
    Some(TextKey::new("editor.row.test.help")),
);
pub const TEST_RUN_BUTTON: TextKey = TextKey::new("editor.button.test_run");
pub const TEST_BUTTON: TextKey = TextKey::new("editor.button.test");
pub const DELETE_ROUTINE: RowCopy = words(
    GROUP_ROUTINE,
    TextKey::new("editor.row.delete_routine.label"),
    Some(TextKey::new("editor.row.delete_routine.help")),
);
pub const DELETE_COMMAND: RowCopy = words(
    GROUP_COMMAND,
    TextKey::new("editor.row.delete_command.label"),
    Some(TextKey::new("editor.row.delete_command.help")),
);
pub const DELETE_BUTTON: TextKey = TextKey::new("editor.button.delete");
pub const DELETE_ROUTINE_QUESTION: TextKey = TextKey::new("editor.confirm.delete_routine");
pub const DELETE_COMMAND_QUESTION: TextKey = TextKey::new("editor.confirm.delete_command");
pub const DELETE_VERB: TextKey = TextKey::new("editor.confirm.delete_verb");
pub const MAKE_ROUTINE: RowCopy = words(
    GROUP_COMMAND,
    TextKey::new("editor.row.make_routine.label"),
    Some(TextKey::new("editor.row.make_routine.help")),
);
pub const MAKE_ROUTINE_BUTTON: TextKey = TextKey::new("editor.button.make_routine");

pub const KIND: RowCopy = words(GROUP_COMMAND, TextKey::new("editor.row.kind.label"), None);
pub const KIND_CHOICES: &[TextKey] = &[
    TextKey::new("editor.choice.kind_open"),
    TextKey::new("editor.choice.kind_run"),
    TextKey::new("editor.choice.kind_action"),
    TextKey::new("editor.choice.kind_search"),
];

/// A field's words, in a command's group or a step's.
pub const fn field_words(step: bool, label: TextKey, help: Option<TextKey>) -> RowCopy {
    words(if step { GROUP_STEPS } else { GROUP_COMMAND }, label, help)
}

pub const SHOW_CHOICES: &[TextKey] = &[
    TextKey::new("editor.choice.show_normal"),
    TextKey::new("editor.choice.show_terminal"),
    TextKey::new("editor.choice.show_hidden"),
];
pub const STATE_CHOICES: &[TextKey] = &[
    TextKey::new("editor.choice.state_normal"),
    TextKey::new("editor.choice.state_maximized"),
    TextKey::new("editor.choice.state_minimized"),
];
pub const FAILURE_CHOICES: &[TextKey] = &[
    TextKey::new("editor.choice.failure_ask"),
    TextKey::new("editor.choice.failure_skip"),
    TextKey::new("editor.choice.failure_stop"),
];
pub const TIMEOUT_CHOICES: &[TextKey] = &[
    TextKey::new("editor.choice.timeout_5"),
    TextKey::new("editor.choice.timeout_15"),
    TextKey::new("editor.choice.timeout_30"),
    TextKey::new("editor.choice.timeout_60"),
    TextKey::new("editor.choice.timeout_120"),
];
pub const WAIT_CHOICES: &[TextKey] = &[
    TextKey::new("editor.choice.wait_half"),
    TextKey::new("editor.choice.wait_1"),
    TextKey::new("editor.choice.wait_2"),
    TextKey::new("editor.choice.wait_5"),
    TextKey::new("editor.choice.wait_10"),
    TextKey::new("editor.choice.wait_30"),
    TextKey::new("editor.choice.wait_window"),
];
pub const TEMPLATE_CHOICES: &[TextKey] = &[
    TextKey::new("editor.template.halves"),
    TextKey::new("editor.template.thirds"),
    TextKey::new("editor.template.two_thirds"),
    TextKey::new("editor.template.quarters"),
    TextKey::new("editor.template.whole"),
];
/// The kinds "+ Add a step" offers, in order.
pub const STEP_KIND_CHOICES: &[TextKey] = &[
    TextKey::new("editor.step_kind.open"),
    TextKey::new("editor.step_kind.app"),
    TextKey::new("editor.step_kind.run"),
    TextKey::new("editor.step_kind.command"),
    TextKey::new("editor.step_kind.action"),
    TextKey::new("editor.step_kind.hive"),
    TextKey::new("editor.step_kind.wait"),
];

pub const ADD_STEP: RowCopy = words(
    GROUP_STEPS,
    TextKey::new("editor.row.add_step.label"),
    Some(TextKey::new("editor.row.add_step.help")),
);
pub const DRAFT: RowCopy = words(GROUP_STEPS, TextKey::new("editor.row.draft.label"), None);
/// The field a new command, or a command changing kind, is finished in.
pub const COMMAND_DRAFT: RowCopy = RowCopy {
    group: GROUP_COMMAND,
    ..DRAFT
};
pub const DRAFT_PATH_HELP: TextKey = TextKey::new("editor.draft.path_help");
pub const DRAFT_APP_HELP: TextKey = TextKey::new("editor.draft.app_help");
pub const DRAFT_RUN_HELP: TextKey = TextKey::new("editor.draft.run_help");
pub const DRAFT_COMMAND_HELP: TextKey = TextKey::new("editor.draft.command_help");
pub const DRAFT_SEARCH_HELP: TextKey = TextKey::new("editor.draft.search_help");
pub const STAGE: RowCopy = words(
    GROUP_LAYOUT,
    TextKey::new("editor.row.stage.label"),
    Some(TextKey::new("editor.row.stage.help")),
);
pub const WHERE_THE_APP_PUTS_IT: TextKey = TextKey::new("editor.button.where_the_app_puts_it");
pub const CHOOSE_BUTTON: TextKey = TextKey::new("editor.button.choose");
pub const BROWSE_BUTTON: TextKey = TextKey::new("editor.button.browse");
pub const DEFAULT_MARK: TemplateKey<1> = TemplateKey::new("editor.default_mark", ["label"]);
pub const IF_OPEN_SKIP: TextKey = TextKey::new("editor.if_open_skip");
pub const NO_WINDOWS: TextKey = TextKey::new("editor.no_windows");
pub const NO_CHOICES: TextKey = TextKey::new("editor.no_choices");

// What a step says of itself.
pub const SAYS_OPEN: TemplateKey<1> = TemplateKey::new("editor.says.open", ["target"]);
pub const SAYS_RUN: TemplateKey<1> = TemplateKey::new("editor.says.run", ["program"]);
pub const SAYS_COMMAND: TemplateKey<1> = TemplateKey::new("editor.says.command", ["name"]);
pub const SAYS_HIVE: TemplateKey<1> = TemplateKey::new("editor.says.hive", ["name"]);
pub const SAYS_WAIT: TemplateKey<1> = TemplateKey::new("editor.says.wait", ["time"]);
pub const SAYS_WAIT_WINDOW: TextKey = TextKey::new("editor.says.wait_window");
pub const SAYS_UNREADABLE: TextKey = TextKey::new("editor.says.unreadable");
pub const SAYS_NUMBERED: TemplateKey<2> =
    TemplateKey::new("editor.says.numbered", ["number", "step"]);
pub const DETAIL_PLACED: TemplateKey<2> =
    TemplateKey::new("editor.detail.placed", ["zone", "screen"]);
pub const DETAIL_WAITS: TemplateKey<1> = TemplateKey::new("editor.detail.waits", ["time"]);
pub const DETAIL_SKIPS: TextKey = TextKey::new("editor.detail.skips");
pub const DETAIL_STOPS: TextKey = TextKey::new("editor.detail.stops");
pub const SCREEN_MAIN: TextKey = TextKey::new("editor.screen.main");
pub const SCREEN_ACTIVE: TextKey = TextKey::new("editor.screen.active");
pub const SCREEN_LEFT: TextKey = TextKey::new("editor.screen.left");
pub const SCREEN_RIGHT: TextKey = TextKey::new("editor.screen.right");
pub const SCREEN_ABOVE: TextKey = TextKey::new("editor.screen.above");
pub const SCREEN_BELOW: TextKey = TextKey::new("editor.screen.below");
pub const SCREEN_REMEMBERED: TextKey = TextKey::new("editor.screen.remembered");

// The history's steps and the status line.
pub const STEP_NEW_ROUTINE: TextKey = TextKey::new("editor.step.new_routine");
pub const STEP_NEW_COMMAND: TemplateKey<1> = TemplateKey::new("editor.step.new_command", ["name"]);
pub const STEP_FIELD: TemplateKey<2> = TemplateKey::new("editor.step.field", ["field", "name"]);
pub const STEP_ADD: TemplateKey<1> = TemplateKey::new("editor.step.add_step", ["name"]);
pub const STEP_MOVE: TemplateKey<1> = TemplateKey::new("editor.step.move_step", ["name"]);
pub const STEP_DUPLICATE: TemplateKey<1> = TemplateKey::new("editor.step.duplicate_step", ["name"]);
pub const STEP_REMOVE: TemplateKey<1> = TemplateKey::new("editor.step.remove_step", ["name"]);
pub const STEP_DELETE: TemplateKey<1> = TemplateKey::new("editor.step.delete", ["name"]);
pub const STEP_MAKE_ROUTINE: TemplateKey<1> =
    TemplateKey::new("editor.step.make_routine", ["name"]);
pub const REFUSED_BREAKS: TemplateKey<1> = TemplateKey::new("editor.refused.breaks", ["name"]);
pub const REFUSED_IN_USE: TemplateKey<1> = TemplateKey::new("editor.refused.in_use", ["name"]);
pub const REFUSED_MISSING: TextKey = TextKey::new("editor.refused.missing");
pub const REFUSED_SEARCH: TextKey = TextKey::new("editor.refused.search");
pub const NEW_ROUTINE_NAME: TextKey = TextKey::new("editor.new_routine_name");
