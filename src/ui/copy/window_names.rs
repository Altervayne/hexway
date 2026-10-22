//! The words the window list and the hive element show beside the apps' own
//! titles.

// -- Crate Imports --
use crate::locale::{PluralKey, TemplateKey, TextKey};

/// After a hung window's title.
pub const NOT_RESPONDING: TextKey = TextKey::new("window_list.not_responding");
/// The row, or the menu row, that opens another window of the app.
pub const NEW_WINDOW: TextKey = TextKey::new("common.new_window");

/// An app in the overflow list that wants attention.
pub const WANTS_YOU: TextKey = TextKey::new("window_list.wants_you");
/// A hung window's title on its preview card.
pub const TITLE_NOT_RESPONDING: TemplateKey<1> =
    TemplateKey::new("preview.title_not_responding", ["title"]);
/// Under the title of a card showing a minimized window as it was when it
/// minimized, and on a hive card's minimized member.
pub const PREVIEW_MINIMIZED: TextKey = TextKey::new("preview.minimized");

/// The naming popover's cell that shows every colour, and the one that
/// folds them back.
pub const MORE_COLOURS: TextKey = TextKey::new("hive.naming.more");
pub const FEWER_COLOURS: TextKey = TextKey::new("hive.naming.fewer");
/// The naming popover's two modes.
pub const MODE_ONLY_THIS: TextKey = TextKey::new("hive.mode.minimizes_others");
pub const MODE_ON_TOP: TextKey = TextKey::new("hive.mode.on_top");
/// The capture panel's Create button, and why it waits.
pub const CREATE_HIVE: PluralKey<0> = PluralKey::new("hive.capture.create", []);
pub const TICK_A_WINDOW: TextKey = TextKey::new("hive.capture.tick_a_window");

/// A Wide bar's hive row, after its name.
pub const HIVE_ACTIVE: TextKey = TextKey::new("hive.row.active");
pub const HIVE_OPEN_OF: PluralKey<1> = PluralKey::new("hive.row.open_of", ["all"]);
pub const HIVE_ALL_OPEN: TextKey = TextKey::new("hive.row.all_open");
pub const HIVE_NONE_OPEN: TextKey = TextKey::new("hive.row.none_open");
/// A closed member's row on a Wide bar, and what its click does.
pub const HIVE_MEMBER_NOT_OPEN: TextKey = TextKey::new("hive.card.not_open");
pub const HIVE_MEMBER_OPEN: TextKey = TextKey::new("hive.row.open");
