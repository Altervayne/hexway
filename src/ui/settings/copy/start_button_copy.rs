//! The words of the Start button rows: Appearance's way to its page, the
//! preview of the main bar's button, what it shows (the logo or an icon, the
//! accent line under it, the search field), its glyph, letters and picture,
//! whether a picture fills it, and where a filling picture sits.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy, page_label};
use crate::locale::{TemplateKey, TextKey};

const GROUP_START_BUTTON: TextKey = TextKey::new("settings.group.start_button");
const GROUP_PREVIEW: TextKey = TextKey::new("settings.group.start_button_preview");
const GROUP_SHOWS: TextKey = TextKey::new("settings.group.start_button_shows");
const GROUP_ICON: TextKey = TextKey::new("settings.group.start_button_icon");

pub const PAGE_START_BUTTON: TextKey = TextKey::new("settings.page.start_button");
pub const START_BUTTON_PAGE: RowCopy = page_label(
    GROUP_START_BUTTON,
    TextKey::new("settings.row.start_button_page.help"),
    TextKey::new("settings.row.start_button_page.keywords"),
);
pub const START_BUTTON_PREVIEW: RowCopy = copy(
    GROUP_PREVIEW,
    TextKey::new("settings.row.start_button_preview.label"),
    TextKey::new("settings.row.start_button_preview.help"),
    TextKey::new("settings.row.start_button_preview.keywords"),
);
/// The preview's views, named under each: at rest, pointed at, Start open.
pub const START_VIEW_NAMES: [TextKey; 3] = [
    TextKey::new("settings.colours.start_view_rest"),
    TextKey::new("settings.colours.start_view_pointed"),
    TextKey::new("settings.colours.start_view_open"),
];
/// In place of the preview while the main bar has not drawn, or there is none.
pub const START_PREVIEW_NONE: TextKey = TextKey::new("settings.row.start_button_preview.none");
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
    GROUP_SHOWS,
    TextKey::new("settings.row.start_button.label"),
    TextKey::new("settings.row.start_button.help"),
    TextKey::new("settings.row.start_button.keywords"),
)
.with_step(TextKey::new("settings.row.start_button.step"));
/// The button's help while an icon is chosen and none is set.
pub const START_BUTTON_UNSET: TextKey = TextKey::new("settings.row.start_button.unset");
pub const START_BUTTON_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.start_button.logo"),
    TextKey::new("settings.choice.start_button.icon"),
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
pub const START_BUTTON_FILL: RowCopy = copy(
    GROUP_ICON,
    TextKey::new("settings.row.start_button_fill.label"),
    TextKey::new("settings.row.start_button_fill.help"),
    TextKey::new("settings.row.start_button_fill.keywords"),
)
.with_step(TextKey::new("settings.row.start_button_fill.step"));
pub const START_BUTTON_UNDERLINE: RowCopy = copy(
    GROUP_SHOWS,
    TextKey::new("settings.row.start_button_underline.label"),
    TextKey::new("settings.row.start_button_underline.help"),
    TextKey::new("settings.row.start_button_underline.keywords"),
)
.with_step(TextKey::new("settings.row.start_button_underline.step"));
/// Why the accent line's switch waits while the logo is chosen.
pub const START_BUTTON_UNDERLINE_LOGO: TextKey = TextKey::new("settings.row.start_button_underline.logo");
pub const START_SEARCH_FIELD: RowCopy = copy(
    GROUP_SHOWS,
    TextKey::new("settings.row.start_search_field.label"),
    TextKey::new("settings.row.start_search_field.help"),
    TextKey::new("settings.row.start_search_field.keywords"),
)
.with_step(TextKey::new("settings.row.start_search_field.step"));
pub const START_SEARCH_FIELD_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.start_search_field.when_room"),
    TextKey::new("settings.choice.start_search_field.off"),
];
/// The field's help while it is wanted and the main bar has no room for it.
pub const START_SEARCH_FIELD_NO_ROOM: TextKey = TextKey::new("settings.row.start_search_field.no_room");
/// The step a picked picture makes.
pub const STEP_START_BUTTON_PICTURE: TextKey = TextKey::new("settings.step.start_button_picture");
