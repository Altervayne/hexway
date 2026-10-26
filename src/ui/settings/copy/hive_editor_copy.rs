//! The words of the hives: the list on the Hives page, and in the editor
//! window the hive's name, colour, mode, members, arrangement, and the ways
//! to save and delete it.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::{PluralKey, TemplateKey, TextKey};

const GROUP_YOUR_HIVES: TextKey = TextKey::new("settings.group.your_hives");
const GROUP_OPEN_HIVE: TextKey = TextKey::new("settings.group.open_hive");
const GROUP_MEMBERS: TextKey = TextKey::new("settings.group.hive_members");
const GROUP_ARRANGEMENT: TextKey = TextKey::new("settings.group.hive_arrangement");

/// A hive in the list: its label is its name.
pub const HIVE_ITEM: RowCopy = RowCopy {
    group: GROUP_YOUR_HIVES,
    label: None,
    help: None,
    keywords: TextKey::new("settings.row.hive_item.keywords"),
    step: None,
    detail: None,
};
/// A hive's line in the list. Its count: its windows.
pub const HIVE_ITEM_WINDOWS: PluralKey<0> = PluralKey::new("settings.row.hive_item.windows", []);
pub const NO_HIVES: RowCopy = copy(
    GROUP_YOUR_HIVES,
    TextKey::new("settings.row.no_hives.label"),
    TextKey::new("settings.row.no_hives.help"),
    TextKey::new("settings.row.no_hives.keywords"),
);

pub const HIVE_NAME: RowCopy = copy(
    GROUP_OPEN_HIVE,
    TextKey::new("settings.row.hive_name.label"),
    TextKey::new("settings.row.hive_name.help"),
    TextKey::new("settings.row.hive_name.keywords"),
);
pub const HIVE_COLOUR: RowCopy = copy(
    GROUP_OPEN_HIVE,
    TextKey::new("settings.row.hive_colour.label"),
    TextKey::new("settings.row.hive_colour.help"),
    TextKey::new("settings.row.hive_colour.keywords"),
);
pub const HIVE_OWN_MODE: RowCopy = copy(
    GROUP_OPEN_HIVE,
    TextKey::new("settings.row.hive_own_mode.label"),
    TextKey::new("settings.row.hive_own_mode.help"),
    TextKey::new("settings.row.hive_own_mode.keywords"),
);
pub const HIVE_OWN_MODE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.hive_own_mode.default"),
    TextKey::new("settings.choice.hive_own_mode.only_this"),
    TextKey::new("settings.choice.hive_own_mode.on_top"),
];

/// A member: its label is the name it was given, else its window's title or
/// its numbered app's name.
pub const HIVE_MEMBER: RowCopy = RowCopy {
    group: GROUP_MEMBERS,
    label: None,
    help: None,
    keywords: TextKey::new("settings.row.hive_member.keywords"),
    step: None,
    detail: None,
};
pub const MEMBER_LEAD: TextKey = TextKey::new("settings.row.hive_member.lead");
pub const MEMBER_OPEN: TextKey = TextKey::new("settings.row.hive_member.open");
pub const MEMBER_CLOSED: TextKey = TextKey::new("settings.row.hive_member.closed");
/// A closed member its hive's rebuild routine has no step for.
pub const MEMBER_NO_STEP: TextKey = TextKey::new("settings.row.hive_member.no_step");
/// The help while a member's name is typed. {label}: its label with no name.
pub const MEMBER_NAME_HELP: TemplateKey<1> = TemplateKey::new("settings.row.hive_member.name_help", ["label"]);
pub const MAKE_LEAD_BUTTON: TextKey = TextKey::new("settings.button.make_lead");
pub const REMOVE_MEMBER_BUTTON: TextKey = TextKey::new("settings.button.remove_member");
pub const RENAME_MEMBER_BUTTON: TextKey = TextKey::new("settings.button.rename_member");

pub const HIVE_ARRANGEMENT: RowCopy = copy(
    GROUP_ARRANGEMENT,
    TextKey::new("settings.row.hive_arrangement.label"),
    TextKey::new("settings.row.hive_arrangement.help"),
    TextKey::new("settings.row.hive_arrangement.keywords"),
);
/// The arrangement's help when none is saved for these screens.
pub const HIVE_NO_ARRANGEMENT: TextKey = TextKey::new("settings.row.hive_arrangement.none");
pub const HIVE_SAVE_ARRANGEMENT: RowCopy = copy(
    GROUP_ARRANGEMENT,
    TextKey::new("settings.row.hive_save_arrangement.label"),
    TextKey::new("settings.row.hive_save_arrangement.help"),
    TextKey::new("settings.row.hive_save_arrangement.keywords"),
);
pub const HIVE_SAVE_ARRANGEMENT_BUTTON: TextKey = TextKey::new("settings.button.hive_save_arrangement");
pub const HIVE_BRING_FORWARD_BUTTON: TextKey = TextKey::new("settings.button.hive_bring_forward");
pub const HIVE_DELETE: RowCopy = copy(
    GROUP_OPEN_HIVE,
    TextKey::new("settings.row.hive_delete.label"),
    TextKey::new("settings.row.hive_delete.help"),
    TextKey::new("settings.row.hive_delete.keywords"),
);
