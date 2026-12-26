//! The words of the Appearance and Bar pages' rows, and their choices.

// -- Crate Imports --
use super::row_copy::{GROUP_RESET, RESET_PAGE_HELP, RowCopy, copy, page_help, page_label};
use crate::locale::{TemplateKey, TextKey};

pub const GROUP_PRESETS: TextKey = TextKey::new("settings.group.presets");
const GROUP_LOOK: TextKey = TextKey::new("settings.group.look");
pub const GROUP_COLOUR: TextKey = TextKey::new("settings.group.colour");
pub const GROUP_DOCK: TextKey = TextKey::new("settings.group.dock");
const GROUP_SIZE: TextKey = TextKey::new("settings.group.size");
const GROUP_MOTION: TextKey = TextKey::new("settings.group.motion");
pub(super) const GROUP_WINDOW_LIST: TextKey = TextKey::new("settings.group.window_list");
const GROUP_CLOCK: TextKey = TextKey::new("settings.group.clock");
const GROUP_SYSTEM_STATUS: TextKey = TextKey::new("settings.group.system_status");

pub const PRESET: RowCopy = copy(
    GROUP_PRESETS,
    TextKey::new("settings.row.preset.label"),
    TextKey::new("settings.row.preset.help"),
    TextKey::new("settings.row.preset.keywords"),
)
.with_step(TextKey::new("settings.row.preset.step"));
/// The row's line while hand-set choices stay. Its names: their labels, as a
/// list.
pub const PRESET_KEEPS: TemplateKey<1> = TemplateKey::new("settings.row.preset.keeps", ["names"]);
/// What that line calls the console details.
pub const DETAILS_NAME: TextKey = TextKey::new("settings.row.preset.details");
pub const PRESET_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.preset.corridor"),
    TextKey::new("settings.choice.preset.bridge"),
    TextKey::new("settings.choice.preset.dock"),
    TextKey::new("settings.choice.preset.night_shift"),
    TextKey::new("settings.choice.preset.deep_space"),
    TextKey::new("settings.choice.preset.mono"),
];

pub const FORM: RowCopy = copy(
    GROUP_LOOK,
    TextKey::new("settings.row.form.label"),
    TextKey::new("settings.row.form.help"),
    TextKey::new("settings.row.form.keywords"),
)
.with_step(TextKey::new("settings.row.form.step"));
pub const FORM_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.form.docked"),
    TextKey::new("settings.choice.form.islands"),
    TextKey::new("settings.choice.form.dock"),
];

pub const BAR_STYLE: RowCopy = copy(
    GROUP_LOOK,
    TextKey::new("settings.row.bar_style.label"),
    TextKey::new("settings.row.bar_style.help"),
    TextKey::new("settings.row.bar_style.keywords"),
)
.with_step(TextKey::new("settings.row.bar_style.step"));
pub const START_STYLE: RowCopy = copy(
    GROUP_LOOK,
    TextKey::new("settings.row.start_style.label"),
    TextKey::new("settings.row.start_style.help"),
    TextKey::new("settings.row.start_style.keywords"),
)
.with_step(TextKey::new("settings.row.start_style.step"));
pub const STYLE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.style.premium"),
    TextKey::new("settings.choice.style.console"),
    TextKey::new("settings.choice.style.glass"),
];

pub const HEXAGON_ISLAND: RowCopy = copy(
    GROUP_LOOK,
    TextKey::new("settings.row.hexagon_island.label"),
    TextKey::new("settings.row.hexagon_island.help"),
    TextKey::new("settings.row.hexagon_island.keywords"),
)
.with_step(TextKey::new("settings.row.hexagon_island.step"));
pub const TODAY_HEXAGON: RowCopy = copy(
    GROUP_LOOK,
    TextKey::new("settings.row.today_hexagon.label"),
    TextKey::new("settings.row.today_hexagon.help"),
    TextKey::new("settings.row.today_hexagon.keywords"),
)
.with_step(TextKey::new("settings.row.today_hexagon.step"));
pub const HEX_BARS: RowCopy = copy(
    GROUP_LOOK,
    TextKey::new("settings.row.hex_bars.label"),
    TextKey::new("settings.row.hex_bars.help"),
    TextKey::new("settings.row.hex_bars.keywords"),
)
.with_step(TextKey::new("settings.row.hex_bars.step"));
pub const CAPS_LABELS: RowCopy = copy(
    GROUP_LOOK,
    TextKey::new("settings.row.caps_labels.label"),
    TextKey::new("settings.row.caps_labels.help"),
    TextKey::new("settings.row.caps_labels.keywords"),
)
.with_step(TextKey::new("settings.row.caps_labels.step"));
pub const QUERY_TIME: RowCopy = copy(
    GROUP_LOOK,
    TextKey::new("settings.row.query_time.label"),
    TextKey::new("settings.row.query_time.help"),
    TextKey::new("settings.row.query_time.keywords"),
)
.with_step(TextKey::new("settings.row.query_time.step"));

pub const ACCENT: RowCopy = copy(
    GROUP_COLOUR,
    TextKey::new("settings.row.accent.label"),
    TextKey::new("settings.row.accent.help"),
    TextKey::new("settings.row.accent.keywords"),
)
.with_step(ACCENT_STEP);
/// The accent as a step names it, for a custom colour as for a curated one.
pub const ACCENT_STEP: TextKey = TextKey::new("settings.row.accent.step");
pub const CUSTOM_ACCENT: RowCopy = copy(
    GROUP_COLOUR,
    TextKey::new("settings.row.custom_accent.label"),
    TextKey::new("settings.row.custom_accent.help"),
    TextKey::new("settings.row.custom_accent.keywords"),
);

pub const DOCK_START: RowCopy = copy(
    GROUP_DOCK,
    TextKey::new("settings.row.dock_start.label"),
    TextKey::new("settings.row.dock_start.help"),
    TextKey::new("settings.row.dock_start.keywords"),
)
.with_step(TextKey::new("settings.row.dock_start.step"));
pub const DOCK_START_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.dock_start.dock"),
    TextKey::new("settings.choice.dock_start.corner"),
];

pub const MAGNIFICATION: RowCopy = copy(
    GROUP_DOCK,
    TextKey::new("settings.row.magnification.label"),
    TextKey::new("settings.row.magnification.help"),
    TextKey::new("settings.row.magnification.keywords"),
)
.with_step(TextKey::new("settings.row.magnification.step"));

pub const THICKNESS: RowCopy = copy(
    GROUP_SIZE,
    TextKey::new("settings.row.thickness.label"),
    TextKey::new("settings.row.thickness.help"),
    TextKey::new("settings.row.thickness.keywords"),
)
.with_step(THICKNESS_STEP);
/// The thickness as a step names it, for one typed in as for one chosen.
pub const THICKNESS_STEP: TextKey = TextKey::new("settings.row.thickness.step");
pub const THICKNESS_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.thickness.small"),
    TextKey::new("settings.choice.thickness.medium"),
    TextKey::new("settings.choice.thickness.large"),
    TextKey::new("settings.choice.thickness.other"),
];

pub const WIDTH: RowCopy = copy(
    GROUP_SIZE,
    TextKey::new("settings.row.width.label"),
    TextKey::new("settings.row.width.help"),
    TextKey::new("settings.row.width.keywords"),
)
.with_step(TextKey::new("settings.row.width.step"));
pub const WIDTH_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.width.slim"),
    TextKey::new("settings.choice.width.wide"),
];

pub const MOTION: RowCopy = copy(
    GROUP_MOTION,
    TextKey::new("settings.row.motion.label"),
    TextKey::new("settings.row.motion.help"),
    TextKey::new("settings.row.motion.keywords"),
)
.with_step(TextKey::new("settings.row.motion.step"));
pub const MOTION_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.motion.follow_windows"),
    TextKey::new("settings.choice.motion.reduced"),
    TextKey::new("settings.choice.motion.off"),
];

pub const RESET_APPEARANCE: RowCopy = page_label(
    GROUP_RESET,
    RESET_PAGE_HELP,
    TextKey::new("settings.row.reset_appearance.keywords"),
);

pub const WINDOW_SCOPE: RowCopy = page_help(
    GROUP_WINDOW_LIST,
    TextKey::new("settings.row.window_scope.label"),
    TextKey::new("settings.row.window_scope.keywords"),
)
.with_step(TextKey::new("settings.row.window_scope.step"));
pub const WINDOW_SCOPE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.screen_windows.this_screen"),
    TextKey::new("settings.choice.screen_windows.all_screens"),
    TextKey::new("settings.choice.screen_windows.main_and_this"),
];
pub const WINDOW_BUTTONS: RowCopy = copy(
    GROUP_WINDOW_LIST,
    TextKey::new("settings.row.window_buttons.label"),
    TextKey::new("settings.row.window_buttons.help"),
    TextKey::new("settings.row.window_buttons.keywords"),
)
.with_step(TextKey::new("settings.row.window_buttons.step"));
pub const WINDOW_BUTTONS_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.window_buttons.icons"),
    TextKey::new("settings.choice.window_buttons.labels"),
    TextKey::new("settings.choice.window_buttons.adaptive"),
];

pub const GROUPING: RowCopy = copy(
    GROUP_WINDOW_LIST,
    TextKey::new("settings.row.grouping.label"),
    TextKey::new("settings.row.grouping.help"),
    TextKey::new("settings.row.grouping.keywords"),
)
.with_step(TextKey::new("settings.row.grouping.step"));
pub const GROUPING_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.grouping.app"),
    TextKey::new("settings.choice.grouping.window"),
];

pub const SHOW_PINS: RowCopy = copy(
    GROUP_WINDOW_LIST,
    TextKey::new("settings.row.show_pins.label"),
    TextKey::new("settings.row.show_pins.help"),
    TextKey::new("settings.row.show_pins.keywords"),
)
.with_step(TextKey::new("settings.row.show_pins.step"));
pub const WIDE_EXPAND: RowCopy = copy(
    GROUP_WINDOW_LIST,
    TextKey::new("settings.row.wide_expand.label"),
    TextKey::new("settings.row.wide_expand.help"),
    TextKey::new("settings.row.wide_expand.keywords"),
)
.with_step(TextKey::new("settings.row.wide_expand.step"));
pub const WIDE_EXPAND_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.wide_expand.always"),
    TextKey::new("settings.choice.wide_expand.active_app"),
    TextKey::new("settings.choice.wide_expand.never"),
];

pub const PREVIEW_DELAY: RowCopy = copy(
    GROUP_WINDOW_LIST,
    TextKey::new("settings.row.preview_delay.label"),
    TextKey::new("settings.row.preview_delay.help"),
    TextKey::new("settings.row.preview_delay.keywords"),
)
.with_step(TextKey::new("settings.row.preview_delay.step"));
pub const PREVIEW_DELAY_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.preview_delay.short"),
    TextKey::new("settings.choice.preview_delay.medium"),
    TextKey::new("settings.choice.preview_delay.long"),
    TextKey::new("settings.choice.preview_delay.off"),
];
pub const MINIMIZED_PREVIEWS: RowCopy = copy(
    GROUP_WINDOW_LIST,
    TextKey::new("settings.row.minimized_previews.label"),
    TextKey::new("settings.row.minimized_previews.help"),
    TextKey::new("settings.row.minimized_previews.keywords"),
)
.with_step(TextKey::new("settings.row.minimized_previews.step"));

pub const CLOCK_SECONDS: RowCopy = copy(
    GROUP_CLOCK,
    TextKey::new("settings.row.clock_seconds.label"),
    TextKey::new("settings.row.clock_seconds.help"),
    TextKey::new("settings.row.clock_seconds.keywords"),
)
.with_step(TextKey::new("settings.row.clock_seconds.step"));
pub const SHOW_DESKTOP_BUTTON: RowCopy = copy(
    super::nav_copy::GROUP_BAR_END,
    TextKey::new("settings.row.show_desktop_button.label"),
    TextKey::new("settings.row.show_desktop_button.help"),
    TextKey::new("settings.row.show_desktop_button.keywords"),
)
.with_step(TextKey::new("settings.row.show_desktop_button.step"));
pub const SAMPLE_INTERVAL: RowCopy = copy(
    GROUP_SYSTEM_STATUS,
    TextKey::new("settings.row.sample_interval.label"),
    TextKey::new("settings.row.sample_interval.help"),
    TextKey::new("settings.row.sample_interval.keywords"),
)
.with_step(TextKey::new("settings.row.sample_interval.step"));
pub const SAMPLE_INTERVAL_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.sample_interval.half_second"),
    TextKey::new("settings.choice.sample_interval.one_second"),
    TextKey::new("settings.choice.sample_interval.two_seconds"),
    TextKey::new("settings.choice.sample_interval.five_seconds"),
];

pub const RESET_BAR: RowCopy = page_label(
    GROUP_RESET,
    RESET_PAGE_HELP,
    TextKey::new("settings.row.reset_bar.keywords"),
);
