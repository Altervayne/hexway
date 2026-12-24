//! The words of where Start, the windows and the media sit: the Alignment
//! rows (the general one on Bar and on Get started, a screen's own on
//! Screens), the two media rows on Bar, their choices, and the lines that say
//! why they wait or what they cannot do here.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy, page_help};
use crate::locale::{TemplateKey, TextKey};

const ALIGNMENT_LABEL: TextKey = TextKey::new("settings.row.alignment.label");
const ALIGNMENT_HELP: TextKey = TextKey::new("settings.row.alignment.help");
const ALIGNMENT_KEYWORDS: TextKey = TextKey::new("settings.row.alignment.keywords");
const ALIGNMENT_STEP: TextKey = TextKey::new("settings.row.alignment.step");

pub const ALIGNMENT: RowCopy =
    copy(super::look_copy::GROUP_WINDOW_LIST, ALIGNMENT_LABEL, ALIGNMENT_HELP, ALIGNMENT_KEYWORDS)
        .with_step(ALIGNMENT_STEP);
/// The same row in Get started's group for the screens.
pub const GET_STARTED_ALIGNMENT: RowCopy =
    copy(super::setup_copy::GROUP_YOUR_SCREENS, ALIGNMENT_LABEL, ALIGNMENT_HELP, ALIGNMENT_KEYWORDS)
        .with_step(ALIGNMENT_STEP);
pub const ALIGNMENT_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.alignment.left"),
    TextKey::new("settings.choice.alignment.centred"),
];

pub const SCREEN_ALIGNMENT: RowCopy = page_help(
    super::screen_copy::GROUP_THIS_SCREEN,
    TextKey::new("settings.row.screen_alignment.label"),
    TextKey::new("settings.row.screen_alignment.keywords"),
)
.with_step(TextKey::new("settings.row.screen_alignment.step"));
/// General, then a screen's own.
pub const SCREEN_ALIGNMENT_CHOICES: &[TextKey] = &[
    super::screen_copy::SAME_EVERYWHERE,
    TextKey::new("settings.choice.alignment.left"),
    TextKey::new("settings.choice.alignment.centred"),
];

pub const MEDIA_PLACE: RowCopy = copy(
    super::nav_copy::GROUP_BAR_END,
    TextKey::new("settings.row.media_place.label"),
    TextKey::new("settings.row.media_place.help"),
    TextKey::new("settings.row.media_place.keywords"),
)
.with_step(TextKey::new("settings.row.media_place.step"));
pub const MEDIA_PLACE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.media_place.middle"),
    TextKey::new("settings.choice.media_place.bar_end"),
];
pub const CENTRED_MEDIA_PLACE: RowCopy = copy(
    super::nav_copy::GROUP_BAR_END,
    TextKey::new("settings.row.centred_media_place.label"),
    TextKey::new("settings.row.centred_media_place.help"),
    TextKey::new("settings.row.media_place.keywords"),
)
.with_step(TextKey::new("settings.row.centred_media_place.step"));
pub const CENTRED_MEDIA_PLACE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.media_place.left"),
    TextKey::new("settings.choice.media_place.bar_end"),
];

// Why the rows wait, or what they cannot do here.
pub const SIDE_BAR_START: TextKey = TextKey::new("settings.reason.side_bar_start");
pub const NOT_USED_IN_DOCK: TextKey = TextKey::new("settings.reason.dock_form");
pub const NEEDS_A_DOCK: TextKey = TextKey::new("settings.reason.needs_dock");
pub const MAGNIFICATION_MOTION: TextKey = TextKey::new("settings.reason.magnification_motion");
pub const MAGNIFICATION_WINDOWS: TextKey = TextKey::new("settings.reason.magnification_windows");
pub const MAGNIFICATION_SAVER: TextKey = TextKey::new("settings.reason.magnification_saver");
pub const MAGNIFICATION_CONTRAST: TextKey = TextKey::new("settings.reason.magnification_contrast");
pub const MAGNIFICATION_SOFTWARE: TextKey = TextKey::new("settings.reason.magnification_software");
pub const EVERY_BAR_CENTRED: TextKey = TextKey::new("settings.reason.every_bar_centred");
pub const NO_BAR_CENTRED: TextKey = TextKey::new("settings.reason.no_bar_centred");
pub const MEDIA_OFF: TextKey = TextKey::new("settings.reason.media_off");
pub const CRAMPED_HERE: TextKey = TextKey::new("settings.reason.cramped_here");
pub const CRAMPED_ON: TemplateKey<1> = TemplateKey::new("settings.reason.cramped_on", ["screen"]);
