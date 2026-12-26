//! The words of a setup file's export and import: Setup's rows, the export's
//! review of its parts and of what leaves the PC, the import's preview of
//! what arrives and what stays out, and the lines each one ends on.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::config::{BundlePart, RECORD_LIMITS};
use crate::locale::{PluralKey, TemplateKey, TextKey};

/// Setup's one group of files: `config.ini`, its locks, a setup file, the
/// backups.
const GROUP_SETUP_FILES: TextKey = TextKey::new("settings.group.files");
pub const EXPORT_SETUP: RowCopy = copy(
    GROUP_SETUP_FILES,
    TextKey::new("settings.row.export_setup.label"),
    TextKey::new("settings.row.export_setup.help"),
    TextKey::new("settings.row.export_setup.keywords"),
);
pub const IMPORT_SETUP: RowCopy = copy(
    GROUP_SETUP_FILES,
    TextKey::new("settings.row.import_setup.label"),
    TextKey::new("settings.row.import_setup.help"),
    TextKey::new("settings.row.import_setup.keywords"),
);
pub const EXPORT_PARTS: RowCopy = copy(
    GROUP_SETUP_FILES,
    TextKey::new("settings.row.export_parts.label"),
    TextKey::new("settings.row.export_parts.help"),
    TextKey::new("settings.row.export_parts.keywords"),
);
pub const EXPORT_LINES: RowCopy = copy(
    GROUP_SETUP_FILES,
    TextKey::new("settings.row.export_lines.label"),
    TextKey::new("settings.row.export_lines.help"),
    TextKey::new("settings.row.export_lines.keywords"),
);
pub const EXPORT_SAVE: RowCopy = copy(
    GROUP_SETUP_FILES,
    TextKey::new("settings.row.export_save.label"),
    TextKey::new("settings.row.export_save.help"),
    TextKey::new("settings.row.export_save.keywords"),
);
pub const EXPORT_CANCEL: RowCopy = copy(
    GROUP_SETUP_FILES,
    TextKey::new("settings.row.export_cancel.label"),
    TextKey::new("settings.row.export_cancel.help"),
    TextKey::new("settings.row.export_cancel.keywords"),
);
pub const IMPORT_LINES: RowCopy = copy(
    GROUP_SETUP_FILES,
    TextKey::new("settings.row.import_lines.label"),
    TextKey::new("settings.row.import_lines.help"),
    TextKey::new("settings.row.import_lines.keywords"),
);
pub const IMPORT_MODE: RowCopy = copy(
    GROUP_SETUP_FILES,
    TextKey::new("settings.row.import_mode.label"),
    TextKey::new("settings.row.import_mode.help"),
    TextKey::new("settings.row.import_mode.keywords"),
);
pub const IMPORT_CONFIRM: RowCopy = copy(
    GROUP_SETUP_FILES,
    TextKey::new("settings.row.import_confirm.label"),
    TextKey::new("settings.row.import_confirm.help"),
    TextKey::new("settings.row.import_confirm.keywords"),
);
pub const IMPORT_CANCEL: RowCopy = copy(
    GROUP_SETUP_FILES,
    TextKey::new("settings.row.import_cancel.label"),
    TextKey::new("settings.row.import_cancel.help"),
    TextKey::new("settings.row.import_cancel.keywords"),
);
pub const EXPORT_BUTTON: TextKey = TextKey::new("settings.button.export_setup");
pub const IMPORT_BUTTON: TextKey = TextKey::new("settings.button.import_setup");
pub const EXPORT_SAVE_BUTTON: TextKey = TextKey::new("settings.button.export_save");
pub const IMPORT_CONFIRM_BUTTON: TextKey = TextKey::new("settings.button.import_confirm");
pub const SETUP_CANCEL_BUTTON: TextKey = TextKey::new("settings.button.setup_cancel");
pub const IMPORT_MODES: [TextKey; 2] = [
    TextKey::new("settings.choice.import_add"),
    TextKey::new("settings.choice.import_replace"),
];
pub const STEP_IMPORT: TextKey = TextKey::new("settings.step.import_setup");

// The export's review.
pub const PART_IN: TextKey = TextKey::new("settings.setup_file.part_in");
pub const PART_OUT: TextKey = TextKey::new("settings.setup_file.part_out");
pub const PART_TAKE: TextKey = TextKey::new("settings.setup_file.part_take");
pub const PART_LEAVE: TextKey = TextKey::new("settings.setup_file.part_leave");
pub const EXPORT_RUNS: PluralKey<0> = PluralKey::new("settings.setup_file.export_runs", []);
pub const EXPORT_PICTURES: PluralKey<0> = PluralKey::new("settings.setup_file.export_pictures", []);
pub const EXPORT_PROFILE: TextKey = TextKey::new("settings.setup_file.export_profile");
/// A window title the file carries. Title: as written.
pub const EXPORT_TITLE: TemplateKey<1> =
    TemplateKey::new("settings.setup_file.export_title", ["title"]);
/// A link to a file the file carries. Link: as written.
pub const EXPORT_FILE_LINK: TemplateKey<1> =
    TemplateKey::new("settings.setup_file.export_file_link", ["link"]);
/// An argument naming the person's folder. Argument: as written.
pub const EXPORT_PROFILE_ARGUMENT: TemplateKey<1> =
    TemplateKey::new("settings.setup_file.export_profile_argument", ["argument"]);
/// A routine the export leaves out. Its name.
pub const EXPORT_HIVE_ROUTINE: TemplateKey<1> =
    TemplateKey::new("settings.setup_file.export_hive_routine", ["name"]);

/// The name of `part` in the export's review.
pub fn part_name(part: BundlePart) -> TextKey {
    match part {
        BundlePart::Look => TextKey::new("settings.setup_file.part_look"),
        BundlePart::Bar => TextKey::new("settings.setup_file.part_bar"),
        BundlePart::Start => TextKey::new("settings.setup_file.part_start"),
        BundlePart::Commands => TextKey::new("settings.setup_file.part_commands"),
        BundlePart::Keyboard => TextKey::new("settings.setup_file.part_keyboard"),
        BundlePart::Hives => TextKey::new("settings.setup_file.part_hives"),
        BundlePart::Screens => TextKey::new("settings.setup_file.part_screens"),
    }
}

// The import's preview and its outcome.
/// What the file brings, as a list. What: the counts, joined.
pub const IMPORT_ADDS: TemplateKey<1> = TemplateKey::new("settings.setup_file.adds", ["what"]);
/// Two counts of a list, joined. First and next: the two.
pub const LIST_AND: TemplateKey<2> = TemplateKey::new("settings.setup_file.and", ["first", "next"]);
pub const IMPORT_NOTHING: TextKey = TextKey::new("settings.setup_file.nothing_to_add");
pub const IMPORT_RUNS: TextKey = TextKey::new("settings.setup_file.runs");
pub const IMPORT_RUNS_FREELY: TextKey = TextKey::new("settings.setup_file.runs_freely");
/// Over the quick ring's items, then an item's own name with what it opens,
/// and an app with the program it falls back to.
pub const RING_OPENS_LINES: TextKey = TextKey::new("settings.setup_file.ring_opens");
pub const RING_ITEM_OPENS: TemplateKey<2> = TemplateKey::new("settings.setup_file.ring_item", ["label", "target"]);
pub const RING_FALLS_BACK: TemplateKey<2> = TemplateKey::new("settings.setup_file.ring_falls_back", ["app", "program"]);
pub const SETUP_PAGES: PluralKey<0> = PluralKey::new("settings.setup_file.pages", []);
pub const SETUP_TILES: PluralKey<0> = PluralKey::new("settings.setup_file.tiles", []);
pub const SETUP_ROUTINES: PluralKey<0> = PluralKey::new("settings.setup_file.routines", []);
pub const SETUP_COMMANDS: PluralKey<0> = PluralKey::new("settings.setup_file.commands", []);
pub const SETUP_PINS: PluralKey<0> = PluralKey::new("settings.setup_file.pins", []);
pub const SETUP_TRAY_ICONS: PluralKey<0> = PluralKey::new("settings.setup_file.tray_icons", []);
pub const SETUP_RING_ITEMS: PluralKey<0> = PluralKey::new("settings.setup_file.ring_items", []);
pub const SETUP_PRESETS: PluralKey<0> = PluralKey::new("settings.setup_file.presets", []);
pub const SETUP_SETTINGS: PluralKey<0> = PluralKey::new("settings.setup_file.settings", []);
pub const SETUP_PICTURES: PluralKey<0> = PluralKey::new("settings.setup_file.pictures", []);
pub const SETUP_LEFT_OUT: PluralKey<0> = PluralKey::new("settings.setup_file.left_out", []);
pub const LEFT_OUT_THERE: PluralKey<0> = PluralKey::new("settings.setup_file.left_out_there", []);
pub const LEFT_OUT_NOT_CARRIED: PluralKey<0> =
    PluralKey::new("settings.setup_file.left_out_not_carried", []);
pub const LEFT_OUT_RING_FULL: PluralKey<0> =
    PluralKey::new("settings.setup_file.left_out_ring_full", []);
pub const LEFT_OUT_PICTURES: PluralKey<0> =
    PluralKey::new("settings.setup_file.left_out_pictures", []);
/// A shortcut left out. Chord: as typed; for: whose it was meant to be.
pub const LEFT_OUT_CHORD: TemplateKey<2> =
    TemplateKey::new("settings.setup_file.left_out_chord", ["chord", "for"]);
/// A shortcut left out. Chord: as typed; for: whose it was meant to be;
/// holder: whose it is.
pub const LEFT_OUT_HELD: TemplateKey<3> = TemplateKey::new(
    "settings.setup_file.left_out_held",
    ["chord", "for", "holder"],
);
/// The file sets no mode, so the person's stays. Mode: the mode kept.
pub const IMPORT_KEPT_MODE: TemplateKey<1> =
    TemplateKey::new("settings.setup_file.kept_mode", ["mode"]);
/// The file, or a preset it chooses, turns the glass style on.
pub const IMPORT_TURNS_GLASS_ON: TextKey = TextKey::new("settings.setup_file.turns_glass_on");
pub const HOLDER_START: TextKey = TextKey::new("settings.setup_file.holder_start");
pub const HOLDER_PUT_BACK: TextKey = TextKey::new("settings.setup_file.holder_put_back");
pub const HOLDER_QUIET: TextKey = TextKey::new("settings.setup_file.holder_quiet");
pub const HOLDER_TRAY: TextKey = TextKey::new("settings.setup_file.holder_tray");
pub const HOLDER_DOCK_STEP: TextKey = TextKey::new("settings.setup_file.holder_dock_step");
pub const HOLDER_HISTORY: TextKey = TextKey::new("settings.setup_file.holder_history");
pub const HOLDER_RING: TextKey = TextKey::new("settings.setup_file.holder_ring");
/// What a replacing import takes out of Start. What: the counts, joined.
pub const IMPORT_REMOVES: TemplateKey<1> =
    TemplateKey::new("settings.setup_file.removes", ["what"]);
pub const IMPORT_REMOVES_HANDED_OVER: PluralKey<0> =
    PluralKey::new("settings.setup_file.removes_handed_over", []);
/// The confirm a replacing import asks through. What: the counts, joined.
pub const IMPORT_REPLACE_QUESTION: TemplateKey<1> =
    TemplateKey::new("settings.confirm.import_replace", ["what"]);
pub const IMPORT_REPLACE_VERB: TextKey = TextKey::new("settings.confirm.import_replace_verb");
pub const SETUP_REPLANNED: TextKey = TextKey::new("settings.setup_file.replanned");
/// What an import did. What: the counts, joined.
pub const SETUP_IMPORTED: TemplateKey<1> =
    TemplateKey::new("settings.setup_file.imported", ["what"]);
pub const SETUP_EXPORTED: TemplateKey<1> =
    TemplateKey::new("settings.setup_file.exported", ["file"]);
pub const SETUP_NOT_EXPORTED: TextKey = TextKey::new("settings.setup_file.not_exported");
pub const SETUP_HEXWAY_OWN: TextKey = TextKey::new("settings.setup_file.hexway_own");
pub const SETUP_NOT_IMPORTED: TextKey = TextKey::new("settings.setup_file.not_imported");
pub const SETUP_NOT_A_SETUP: TextKey = TextKey::new("settings.setup_file.not_a_setup");
pub const SETUP_NEWER: TextKey = TextKey::new("settings.setup_file.newer");
pub const SETUP_EMPTY: TextKey = TextKey::new("settings.setup_file.empty");
/// A file past a record limit. Limit: the most taken; what: the records,
/// as counted.
pub const SETUP_TOO_MANY: TemplateKey<2> =
    TemplateKey::new("settings.setup_file.too_many", ["limit", "what"]);

/// The words each record limit counts its class in, in the order of the
/// limits, then the words of the limit on every record.
pub const LIMIT_CLASSES: [TextKey; RECORD_LIMITS.len() + 1] = [
    TextKey::new("settings.setup_file.class_pages"),
    TextKey::new("settings.setup_file.class_folders"),
    TextKey::new("settings.setup_file.class_tiles"),
    TextKey::new("settings.setup_file.class_commands"),
    TextKey::new("settings.setup_file.class_routines"),
    TextKey::new("settings.setup_file.class_steps"),
    TextKey::new("settings.setup_file.class_pins"),
    TextKey::new("settings.setup_file.class_pictures"),
    TextKey::new("settings.setup_file.class_tray_icons"),
    TextKey::new("settings.setup_file.class_labels"),
    TextKey::new("settings.setup_file.class_containers"),
    TextKey::new("settings.setup_file.class_tabs"),
    TextKey::new("settings.setup_file.class_ring_items"),
    TextKey::new("settings.setup_file.class_ring_items"),
    TextKey::new("settings.setup_file.class_records"),
];
