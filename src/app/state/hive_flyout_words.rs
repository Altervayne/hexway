//! The words of a hive's card, its menu, a window menu's hive rows and the
//! capture panel. Each surface is built when it opens and closes on a
//! language change, so its rows hold text worded then.

// -- Crate Imports --
use crate::locale::{PluralKey, TemplateKey, TextKey};

// A hive's card.
pub(super) const CARD_ALL_OPEN: PluralKey<0> = PluralKey::new("hive.card.all_open", []);
pub(super) const CARD_DETAIL: TemplateKey<2> =
    TemplateKey::new("hive.card.detail", ["open", "mode"]);
pub(super) const CARD_UNREADABLE: TextKey = TextKey::new("hive.card.unreadable");
pub(super) const CARD_NOT_OPEN: TextKey = TextKey::new("hive.card.not_open");
pub(super) const CARD_PICK: TextKey = TextKey::new("hive.card.pick");
pub(super) const CARD_OTHER_DESKTOP: TextKey = TextKey::new("hive.card.other_desktop");
pub(super) const CARD_ADMINISTRATOR: TextKey = TextKey::new("hive.card.administrator");
pub(super) const CARD_LEAD: TextKey = TextKey::new("hive.card.lead");
pub(super) const CARD_OPEN_APP: TemplateKey<1> = TemplateKey::new("hive.card.open_app", ["app"]);
pub(super) const CARD_SHIFT_KEEP: TextKey = TextKey::new("hive.card.shift_keep");
pub(super) const CARD_SHIFT_MINIMIZE: TextKey = TextKey::new("hive.card.shift_minimize");

// A hive's menu, and its card's actions.
pub(super) const BRING_FORWARD: TextKey = TextKey::new("hive.menu.bring_forward");
pub(super) const BRING_FORWARD_KEEP: TextKey = TextKey::new("hive.menu.bring_forward_keep");
pub(super) const BRING_FORWARD_MINIMIZE: TextKey = TextKey::new("hive.menu.bring_forward_minimize");
pub(super) const PUT_BACK: TextKey = TextKey::new("hive.menu.put_back");
pub(super) const PUT_WINDOWS_BACK: TextKey = TextKey::new("hive.menu.put_windows_back");
pub(super) const SAVE_ARRANGEMENT: TextKey = TextKey::new("hive.menu.save_arrangement");
pub(super) const NONE_OPEN: TextKey = TextKey::new("hive.menu.none_open");
pub(super) const EDIT_HIVE: TextKey = TextKey::new("hive.menu.edit_hive");
pub(super) const RENAME_HIVE: TextKey = TextKey::new("hive.menu.rename");
pub(super) const DELETE_HIVE: TextKey = TextKey::new("hive.menu.delete_hive");
pub(super) const DELETE_QUESTION: TextKey = TextKey::new("hive.menu.delete_question");
pub(super) const USED_BY: TemplateKey<1> = TemplateKey::new("hive.menu.used_by", ["routine"]);
/// A member window's way to its hive's editor. {hive}: the hive's name.
pub(super) const EDIT_NAMED: TemplateKey<1> = TemplateKey::new("hive.menu.edit_named", ["hive"]);

// A window menu's hive rows.
pub(super) const CANNOT_MOVE: TextKey = TextKey::new("hive.menu.cannot_move");
pub(super) const FROM_THIS_WINDOW: TextKey = TextKey::new("hive.menu.from_this_window");
pub(super) const FROM_OPEN_WINDOWS: TextKey = TextKey::new("hive.menu.from_open_windows");
pub(super) const REMOVE_FROM: TemplateKey<1> = TemplateKey::new("hive.menu.remove_from", ["hive"]);
pub(super) const ADD_TO: TemplateKey<1> = TemplateKey::new("hive.menu.add_to", ["hive"]);
pub(super) const NAME_IN: TemplateKey<1> = TemplateKey::new("hive.menu.name_in", ["hive"]);

// The capture panel.
pub(super) const CAPTURE_HEADING: TextKey = TextKey::new("hive.capture.heading");
pub(super) const CAPTURE_ADMINISTRATOR: TextKey = TextKey::new("hive.capture.administrator");
pub(super) const CAPTURE_HUNG: TextKey = TextKey::new("hive.capture.not_responding");
pub(super) const CAPTURE_NOTE: TextKey = TextKey::new("hive.capture.note");
pub(super) const CANCEL: TextKey = TextKey::new("common.cancel");

// The naming popover.
pub(super) const NAMING_DONE: TextKey = TextKey::new("hive.naming.done");
pub(super) const NAMING_ICON: TextKey = TextKey::new("hive.naming.icon");
