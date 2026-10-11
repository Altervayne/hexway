//! The words of the Start button rows: Appearance's way to its page, how it
//! looks on four kinds of bar, what it shows, its glyph, letters and
//! picture, where a picture filling it sits, and the corridor line under it.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::{TemplateKey, TextKey};

const GROUP_START_BUTTON: TextKey = TextKey::new("settings.group.start_button");
const GROUP_PREVIEW: TextKey = TextKey::new("settings.group.start_button_preview");
const GROUP_ICON: TextKey = TextKey::new("settings.group.start_button_icon");

pub const PAGE_START_BUTTON: TextKey = TextKey::new("settings.page.start_button");
pub const START_BUTTON_PAGE: RowCopy = copy(
    GROUP_START_BUTTON,
    TextKey::new("settings.row.start_button_page.label"),
    TextKey::new("settings.row.start_button_page.help"),
    TextKey::new("settings.row.start_button_page.keywords"),
);
pub const START_BUTTON_PAGE_BUTTON: TextKey = TextKey::new("settings.button.start_button_page");
pub const START_BUTTON_CROPS: RowCopy = copy(
    GROUP_PREVIEW,
    TextKey::new("settings.row.start_button_crops.label"),
    TextKey::new("settings.row.start_button_crops.help"),
    TextKey::new("settings.row.start_button_crops.keywords"),
);
/// The crops' names: a docked bar, islands, console islands, a slim side bar.
pub const CROP_NAMES: [TextKey; 4] = [
    TextKey::new("settings.colours.crop_docked"),
    TextKey::new("settings.colours.crop_islands"),
    TextKey::new("settings.colours.crop_console"),
    TextKey::new("settings.colours.crop_slim"),
];
pub const START_BUTTON_GLYPHS: RowCopy = copy(
    GROUP_ICON,
    TextKey::new("settings.row.start_button_glyphs.label"),
    TextKey::new("settings.row.start_button_glyphs.help"),
    TextKey::new("settings.row.start_button_glyphs.keywords"),
);
pub const START_BUTTON_LETTERS: RowCopy = copy(
    GROUP_ICON,
    TextKey::new("settings.row.start_button_letters.label"),
    TextKey::new("settings.row.start_button_letters.help"),
    TextKey::new("settings.row.start_button_letters.keywords"),
);
pub const START_BUTTON_LETTERS_REFUSED: TextKey = TextKey::new("settings.refusal.start_button_letters");
pub const START_BUTTON_CROP: RowCopy = copy(
    GROUP_ICON,
    TextKey::new("settings.row.start_button_crop.label"),
    TextKey::new("settings.row.start_button_crop.help"),
    TextKey::new("settings.row.start_button_crop.keywords"),
);
/// The crop stage's zoom, its value, and its way back to the middle.
pub const CROP_ZOOM: TextKey = TextKey::new("settings.colours.zoom");
pub const CROP_ZOOM_VALUE: TemplateKey<1> = TemplateKey::new("settings.colours.zoom_value", ["value"]);
pub const CROP_RESET_POSITION: TextKey = TextKey::new("settings.colours.reset_position");
pub const STEP_START_BUTTON_POSITION: TextKey = TextKey::new("settings.step.start_button_position");

pub const START_BUTTON: RowCopy = copy(
    GROUP_START_BUTTON,
    TextKey::new("settings.row.start_button.label"),
    TextKey::new("settings.row.start_button.help"),
    TextKey::new("settings.row.start_button.keywords"),
)
.with_step(TextKey::new("settings.row.start_button.step"));
pub const START_BUTTON_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.start_button.mark"),
    TextKey::new("settings.choice.start_button.icon"),
    TextKey::new("settings.choice.start_button.fill"),
];
pub const START_BUTTON_PICTURE: RowCopy = copy(
    GROUP_ICON,
    TextKey::new("settings.row.start_button_picture.label"),
    TextKey::new("settings.row.start_button_picture.help"),
    TextKey::new("settings.row.start_button_picture.keywords"),
)
.with_step(TextKey::new("settings.row.start_button_picture.step"));
/// The picture row's help once a picture is set.
pub const START_BUTTON_PICTURE_SET: TextKey = TextKey::new("settings.row.start_button_picture.set");
pub const START_BUTTON_PICTURE_BUTTON: TextKey = TextKey::new("settings.button.start_button_picture");
pub const START_BUTTON_UNDERLINE: RowCopy = copy(
    GROUP_START_BUTTON,
    TextKey::new("settings.row.start_button_underline.label"),
    TextKey::new("settings.row.start_button_underline.help"),
    TextKey::new("settings.row.start_button_underline.keywords"),
)
.with_step(TextKey::new("settings.row.start_button_underline.step"));
/// The step a picked picture makes.
pub const STEP_START_BUTTON_PICTURE: TextKey = TextKey::new("settings.step.start_button_picture");
