//! The words of the colours: Appearance's surfaces row and its way to the
//! Colours page, the page's mode, preview, seeds and the accent's verdict on
//! both grounds, checks, tile and hive colours, presets and reset, and the
//! person's presets on Appearance.

// -- Crate Imports --
use super::look_copy::{GROUP_COLOUR, GROUP_PRESETS};
use super::row_copy::{GROUP_RESET, RowCopy, copy, page_label};
use crate::locale::{TemplateKey, TextKey};

pub const PAGE_COLOURS: TextKey = TextKey::new("settings.page.colours");
const GROUP_PREVIEW: TextKey = TextKey::new("settings.group.colours_preview");
const GROUP_SEEDS: TextKey = TextKey::new("settings.group.seeds");
const GROUP_CHECKS: TextKey = TextKey::new("settings.group.checks");
const GROUP_OBJECT_COLOURS: TextKey = TextKey::new("settings.group.object_colours");

/// The settings as a step names them mid-sentence: "Surfaces to #1A1612".
pub const PRESET_STEP: TextKey = TextKey::new("settings.row.preset.step");
pub const SURFACES_STEP: TextKey = TextKey::new("settings.row.surfaces.step");
pub const TEXT_STEP: TextKey = TextKey::new("settings.row.seed_text.step");

pub const SURFACES: RowCopy = copy(
    GROUP_COLOUR,
    TextKey::new("settings.row.surfaces.label"),
    TextKey::new("settings.row.surfaces.help"),
    TextKey::new("settings.row.surfaces.keywords"),
)
.with_step(SURFACES_STEP);
/// The surface families by name: the dark ones, then the light ones.
pub const SURFACE_FAMILIES: [TextKey; 6] = [
    TextKey::new("settings.choice.surfaces.warm"),
    TextKey::new("settings.choice.surfaces.graphite"),
    TextKey::new("settings.choice.surfaces.void"),
    TextKey::new("settings.choice.surfaces.parchment"),
    TextKey::new("settings.choice.surfaces.fog"),
    TextKey::new("settings.choice.surfaces.daylight"),
];
pub const MODE: RowCopy = copy(
    GROUP_COLOUR,
    TextKey::new("settings.row.mode.label"),
    TextKey::new("settings.row.mode.help"),
    TextKey::new("settings.row.mode.keywords"),
)
.with_step(TextKey::new("settings.row.mode.step"));
/// The modes by name, in `ColourMode::ALL` order.
pub const MODE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.mode.dark"),
    TextKey::new("settings.choice.mode.light"),
    TextKey::new("settings.choice.mode.system"),
];
pub const CUSTOMIZE_COLOURS: RowCopy = page_label(
    GROUP_COLOUR,
    TextKey::new("settings.row.customize_colours.help"),
    TextKey::new("settings.row.customize_colours.keywords"),
);

pub const THEME_PREVIEW: RowCopy = copy(
    GROUP_PREVIEW,
    TextKey::new("settings.row.theme_preview.label"),
    TextKey::new("settings.row.theme_preview.help"),
    TextKey::new("settings.row.theme_preview.keywords"),
);
/// The preview's crops, and what each shows.
pub const CROP_START: TextKey = TextKey::new("settings.colours.crop_start");
pub const CROP_CONTROLS: TextKey = TextKey::new("settings.colours.crop_controls");
pub const CROP_RESULTS: TextKey = TextKey::new("settings.colours.crop_results");
pub const SPECIMEN_SEARCH: TextKey = TextKey::new("settings.colours.specimen_search");
pub const SPECIMEN_CHIP: TextKey = TextKey::new("settings.colours.specimen_chip");
pub const SPECIMEN_TILE: TextKey = TextKey::new("settings.colours.specimen_tile");
pub const SPECIMEN_DONE: TextKey = TextKey::new("settings.colours.specimen_done");
pub const SPECIMEN_FAILED: TextKey = TextKey::new("settings.colours.specimen_failed");
pub const SPECIMEN_SELECTED: TextKey = TextKey::new("settings.colours.specimen_selected");
pub const SPECIMEN_ROW: TextKey = TextKey::new("settings.colours.specimen_row");
pub const SPECIMEN_CONFIRM: TextKey = TextKey::new("settings.colours.specimen_confirm");
/// The chip over the preview while it shows the ground not drawn now.
pub const PREVIEWING_LIGHT: TextKey = TextKey::new("settings.colours.previewing_light");
pub const PREVIEWING_DARK: TextKey = TextKey::new("settings.colours.previewing_dark");

pub const SEED_ACCENT: RowCopy = copy(
    GROUP_SEEDS,
    TextKey::new("settings.row.seed_accent.label"),
    TextKey::new("settings.row.seed_accent.help"),
    TextKey::new("settings.row.seed_accent.keywords"),
)
.with_step(TextKey::new("settings.row.seed_accent.step"));
pub const SEED_SURFACES: RowCopy = copy(
    GROUP_SEEDS,
    TextKey::new("settings.row.seed_surfaces.label"),
    TextKey::new("settings.row.seed_surfaces.help"),
    TextKey::new("settings.row.seed_surfaces.keywords"),
)
.with_step(TextKey::new("settings.row.seed_surfaces.step"));
pub const SEED_TEXT: RowCopy = copy(
    GROUP_SEEDS,
    TextKey::new("settings.row.seed_text.label"),
    TextKey::new("settings.row.seed_text.help"),
    TextKey::new("settings.row.seed_text.keywords"),
)
.with_step(TEXT_STEP);
/// A slider's channel names.
pub const CHANNEL_HUE: TextKey = TextKey::new("settings.colours.hue");
pub const CHANNEL_SATURATION: TextKey = TextKey::new("settings.colours.saturation");
pub const CHANNEL_CHROMA: TextKey = TextKey::new("settings.colours.chroma");
pub const CHANNEL_LIGHTNESS: TextKey = TextKey::new("settings.colours.lightness");
/// Under the accent's sliders when part of a track is out of reach.
pub const SEED_STOPPED: TextKey = TextKey::new("settings.colours.stopped");
/// The accent's verdict on each ground, and the colours it is measured
/// between. Each colour: `#RRGGBB`, the accent as drawn, then the surface.
pub const ON_DARK: TextKey = TextKey::new("settings.colours.on_dark");
pub const ON_LIGHT: TextKey = TextKey::new("settings.colours.on_light");
pub const VERDICT_ON: TemplateKey<2> = TemplateKey::new("settings.colours.verdict_on", ["accent", "surface"]);
/// An accent refused on the surfaces and text drawn, and the one used.
pub const ACCENT_REFUSED_DARK: TemplateKey<2> =
    TemplateKey::new("settings.colours.accent_refused_dark", ["accent", "used"]);
pub const ACCENT_REFUSED_UNREADABLE: TemplateKey<2> =
    TemplateKey::new("settings.colours.accent_refused_unreadable", ["accent", "used"]);
pub const ACCENT_REFUSED_ALERT: TemplateKey<2> =
    TemplateKey::new("settings.colours.accent_refused_alert", ["accent", "used"]);
/// A surface or text seed held in its range, and the colour drawn.
pub const SEED_CLAMPED: TemplateKey<2> =
    TemplateKey::new("settings.colours.seed_clamped", ["used", "seed"]);
pub const USE_NEAREST: TextKey = TextKey::new("settings.colours.use_nearest");
pub const NEAREST_HINT: TextKey = TextKey::new("settings.colours.nearest_hint");

pub const THEME_CHECKS: RowCopy = copy(
    GROUP_CHECKS,
    TextKey::new("settings.row.theme_checks.label"),
    TextKey::new("settings.row.theme_checks.help"),
    TextKey::new("settings.row.theme_checks.keywords"),
);
/// The nine rules, in the guards' order.
pub const CHECK_NAMES: [TextKey; 9] = [
    TextKey::new("settings.colours.check_text"),
    TextKey::new("settings.colours.check_hints"),
    TextKey::new("settings.colours.check_accent"),
    TextKey::new("settings.colours.check_on_accent"),
    TextKey::new("settings.colours.check_alert_distance"),
    TextKey::new("settings.colours.check_alert"),
    TextKey::new("settings.colours.check_active_line"),
    TextKey::new("settings.colours.check_paused"),
    TextKey::new("settings.colours.check_paused_distance"),
];
/// A check's measure: a contrast ratio, a hue distance in degrees, a
/// lightness distance in points. Each value: the number.
pub const CHECK_RATIO: TemplateKey<1> = TemplateKey::new("settings.colours.check_ratio", ["value"]);
pub const CHECK_DEGREES: TemplateKey<1> =
    TemplateKey::new("settings.colours.check_degrees", ["value"]);
pub const CHECK_POINTS: TemplateKey<1> = TemplateKey::new("settings.colours.check_points", ["value"]);
pub const CHECK_PASS: TextKey = TextKey::new("settings.colours.check_pass");
pub const CHECK_FAIL: TextKey = TextKey::new("settings.colours.check_fail");
pub const CHECK_MOVED: TextKey = TextKey::new("settings.colours.check_moved");

pub const OBJECT_COLOURS: RowCopy = copy(
    GROUP_OBJECT_COLOURS,
    TextKey::new("settings.row.object_colours.label"),
    TextKey::new("settings.row.object_colours.help"),
    TextKey::new("settings.row.object_colours.keywords"),
);
pub const ADD_OBJECT_COLOUR: RowCopy = copy(
    GROUP_OBJECT_COLOURS,
    TextKey::new("settings.row.add_object_colour.label"),
    TextKey::new("settings.row.add_object_colour.help"),
    TextKey::new("settings.row.add_object_colour.keywords"),
);
pub const OBJECT_COLOUR_UNREADABLE: TextKey = TextKey::new("settings.refusal.object_colour");
/// The step adding an object colour. Its colour: `#RRGGBB`.
pub const STEP_OBJECT_COLOUR: TemplateKey<1> =
    TemplateKey::new("settings.step.object_colour", ["colour"]);

pub const SAVE_PRESET: RowCopy = copy(
    GROUP_PRESETS,
    TextKey::new("settings.row.save_preset.label"),
    TextKey::new("settings.row.save_preset.help"),
    TextKey::new("settings.row.save_preset.keywords"),
);
pub const SAVE_PRESET_BUTTON: TextKey = TextKey::new("settings.button.save_preset");
pub const RESET_COLOURS: RowCopy = copy(
    GROUP_RESET,
    TextKey::new("settings.row.reset_colours.label"),
    TextKey::new("settings.row.reset_colours.help"),
    TextKey::new("settings.row.reset_colours.keywords"),
);
pub const RESET_COLOURS_BUTTON: TextKey = TextKey::new("settings.button.reset_colours");
pub const STEP_RESET_COLOURS: TextKey = TextKey::new("settings.step.reset_colours");

/// A preset of the person's own on Appearance: its label is its name.
pub const USER_PRESET: RowCopy = RowCopy {
    group: GROUP_PRESETS,
    label: None,
    help: None,
    keywords: TextKey::new("settings.row.user_preset.keywords"),
    step: None,
    detail: None,
};
/// A user preset's help. Its base: the built-in preset's name.
pub const USER_PRESET_BASED: TemplateKey<1> =
    TemplateKey::new("settings.row.user_preset.based", ["base"]);
pub const USER_PRESET_IN_USE: TextKey = TextKey::new("settings.row.user_preset.in_use");
pub const USE_PRESET: TextKey = TextKey::new("settings.button.use_preset");
pub const DELETE_PRESET: TextKey = TextKey::new("settings.button.delete_preset");
/// A preset's name when it has none, and a saved preset's first name. Its
/// number: the presets there would be with it.
pub const PRESET_NAMED: TemplateKey<1> = TemplateKey::new("settings.colours.preset_named", ["number"]);
/// The steps of the person's presets. Each name: the preset's.
pub const STEP_PRESET_SAVED: TemplateKey<1> =
    TemplateKey::new("settings.step.preset_saved", ["name"]);
pub const STEP_PRESET_RENAMED: TemplateKey<1> =
    TemplateKey::new("settings.step.preset_renamed", ["name"]);
pub const STEP_PRESET_DELETED: TemplateKey<1> =
    TemplateKey::new("settings.step.preset_deleted", ["name"]);
