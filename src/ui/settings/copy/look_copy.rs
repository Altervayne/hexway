//! The words of the Appearance and Bar pages' rows, and their choices.

// -- Crate Imports --
use super::row_copy::{GROUP_RESET, RESET_PAGE_HELP, RowCopy, copy};

const GROUP_PRESETS: &str = "Presets";
const GROUP_LOOK: &str = "Look";
const GROUP_COLOUR: &str = "Colour";
const GROUP_SIZE: &str = "Size";
const GROUP_MOTION: &str = "Motion";
const GROUP_WINDOW_LIST: &str = "Window list";
const GROUP_CLOCK: &str = "Clock";
const GROUP_SYSTEM_STATUS: &str = "System status";

pub const PRESET: RowCopy = copy(
    GROUP_PRESETS,
    "Preset",
    "A whole look at once. Settings you changed yourself stay as they are.",
    "theme preset corridor bridge dock night shift deep space mono look",
);
pub const PRESET_CHOICES: &[&str] = &[
    "Corridor",
    "Bridge",
    "Dock",
    "Night shift",
    "Deep space",
    "Mono",
];

pub const FORM: RowCopy = copy(
    GROUP_LOOK,
    "Form",
    "A full-width docked strip, or islands off the screen edge.",
    "docked islands floating strip shape",
);
pub const FORM_CHOICES: &[&str] = &["Docked", "Islands"];

pub const BAR_STYLE: RowCopy = copy(
    GROUP_LOOK,
    "Bar style",
    "Restrained premium, or the all-in console.",
    "premium console aesthetic sci-fi bar look",
);
pub const START_STYLE: RowCopy = copy(
    GROUP_LOOK,
    "Start style",
    "Start, menus and this window, apart from the bar.",
    "premium console start menu flyouts style",
);
pub const STYLE_CHOICES: &[&str] = &["Premium", "Console"];

pub const HEXAGON_ISLAND: RowCopy = copy(
    GROUP_LOOK,
    "Hexagon Start island",
    "The Start button is a stretched hexagon.",
    "console details hexagon island start button",
);
pub const TODAY_HEXAGON: RowCopy = copy(
    GROUP_LOOK,
    "Today as a hexagon",
    "Today is a filled hexagon in the calendar, not a circle.",
    "console details today calendar hexagon",
);
pub const HEX_BARS: RowCopy = copy(
    GROUP_LOOK,
    "Hex-bar indicators",
    "Running and active marks with angled ends.",
    "console details indicators marks hex bars running active",
);
pub const CAPS_LABELS: RowCopy = copy(
    GROUP_LOOK,
    "Capital telemetry labels",
    "CPU and RAM labels in small capitals.",
    "console details caps capitals telemetry labels",
);
pub const QUERY_TIME: RowCopy = copy(
    GROUP_LOOK,
    "Query time in Start",
    "How long a search took, in Start's footer.",
    "console details query time search footer",
);

pub const ACCENT: RowCopy = copy(
    GROUP_COLOUR,
    "Accent",
    "Orange is Corridor's own. Every accent keeps the hexagon and the one resting stroke.",
    "accent colour color orange cyan theme highlight custom",
);
pub const CUSTOM_ACCENT: RowCopy = copy(
    GROUP_COLOUR,
    "Custom accent",
    "A #RRGGBB colour. Refused when text on it would be hard to read, or when it is close to the alert red.",
    "custom accent hex colour color picker contrast",
);

pub const THICKNESS: RowCopy = copy(
    GROUP_SIZE,
    "Thickness",
    "Top and bottom bars. Other takes 16 to 256.",
    "small taskbar size thickness height density compact thin",
);
pub const THICKNESS_CHOICES: &[&str] = &["32", "40", "48", "Other..."];

pub const WIDTH: RowCopy = copy(
    GROUP_SIZE,
    "Width",
    "Left and right bars. Wide shows each window's title.",
    "vertical width slim wide side bar",
);
pub const WIDTH_CHOICES: &[&str] = &["Slim 56", "Wide 240"];

pub const MOTION: RowCopy = copy(
    GROUP_MOTION,
    "Motion",
    "Reduced runs every animation at half its length. Off stops them all.",
    "motion animation reduce off accessibility",
);
pub const MOTION_CHOICES: &[&str] = &["Follow Windows", "Reduced", "Off"];

pub const RESET_APPEARANCE: RowCopy = copy(
    GROUP_RESET,
    "Reset Appearance to defaults",
    RESET_PAGE_HELP,
    "reset appearance defaults",
);

pub const WINDOW_BUTTONS: RowCopy = copy(
    GROUP_WINDOW_LIST,
    "Window buttons",
    "Labels shrink before anything overflows; Adaptive switches to icons when full.",
    "window buttons labels icons titles adaptive taskbar combine",
);
pub const WINDOW_BUTTONS_CHOICES: &[&str] = &["Icons", "Labels", "Adaptive"];

pub const GROUPING: RowCopy = copy(
    GROUP_WINDOW_LIST,
    "Grouping",
    "One button per app with a count, or one per window.",
    "combine taskbar buttons grouping group per app per window",
);
pub const GROUPING_CHOICES: &[&str] = &["One per app", "One per window"];

pub const SHOW_PINS: RowCopy = copy(
    GROUP_WINDOW_LIST,
    "Pinned apps on the bar",
    "Off: pinned apps launch from Start only.",
    "pinned pin apps bar launch",
);
pub const WIDE_EXPAND: RowCopy = copy(
    GROUP_WINDOW_LIST,
    "Wide bar: windows under their app",
    "Active app only keeps the tree calm.",
    "tree expand wide vertical windows titles group",
);
pub const WIDE_EXPAND_CHOICES: &[&str] = &["Always", "Active app", "Never"];

pub const PREVIEW_DELAY: RowCopy = copy(
    GROUP_WINDOW_LIST,
    "Hover preview delay",
    "How long the pointer rests on a button before its windows' previews show.",
    "hover preview delay thumbnail time peek",
);
pub const PREVIEW_DELAY_CHOICES: &[&str] = &["200 ms", "400 ms", "700 ms", "Off"];

pub const CLOCK_SECONDS: RowCopy = copy(
    GROUP_CLOCK,
    "Show seconds",
    "Console bars always show them.",
    "clock seconds time",
);
pub const SAMPLE_INTERVAL: RowCopy = copy(
    GROUP_SYSTEM_STATUS,
    "Sample interval",
    "How often CPU, RAM and the network are read.",
    "sample interval telemetry refresh rate cpu ram",
);
pub const SAMPLE_INTERVAL_CHOICES: &[&str] = &["0.5 s", "1 s", "2 s", "5 s"];

pub const RESET_BAR: RowCopy = copy(
    GROUP_RESET,
    "Reset Bar to defaults",
    RESET_PAGE_HELP,
    "reset bar defaults",
);
