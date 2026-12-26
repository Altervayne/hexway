//! The words of glass on Appearance: the material and the lens's colour, what
//! the two style rows say of a style that covers all of Hexway, and why glass
//! shows as solid colour now.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::{TemplateKey, TextKey};

const GROUP_GLASS: TextKey = TextKey::new("settings.group.glass");

pub const MATERIAL: RowCopy = copy(
    GROUP_GLASS,
    TextKey::new("settings.row.material.label"),
    TextKey::new("settings.row.material.help"),
    TextKey::new("settings.row.material.keywords"),
)
.with_step(MATERIAL_STEP);
pub const MATERIAL_STEP: TextKey = TextKey::new("settings.row.material.step");
/// The materials' names, in the row's order.
pub const MATERIAL_CHOICES: [TextKey; 3] = [
    TextKey::new("settings.choice.material.frosted"),
    TextKey::new("settings.choice.material.smoked"),
    TextKey::new("settings.choice.material.lens"),
];
/// What each is, under its name; smoked glass is another one in light mode.
pub const MATERIAL_WORDS: [TextKey; 3] = [
    TextKey::new("settings.choice.material.frosted_words"),
    TextKey::new("settings.choice.material.smoked_words"),
    TextKey::new("settings.choice.material.lens_words"),
];
pub const SMOKED_LIGHT_WORDS: TextKey = TextKey::new("settings.choice.material.smoked_light_words");

pub const LENS_COLOUR: RowCopy = copy(
    GROUP_GLASS,
    TextKey::new("settings.row.lens_colour.label"),
    TextKey::new("settings.row.lens_colour.help"),
    TextKey::new("settings.row.lens_colour.keywords"),
)
.with_step(LENS_COLOUR_STEP);
pub const LENS_COLOUR_STEP: TextKey = TextKey::new("settings.row.lens_colour.step");
/// Under the lens's sliders: how it is drawn apart from the colour picked,
/// else which way its text runs.
pub const LENS_LIGHTER: TextKey = TextKey::new("settings.colours.lens_lighter");
pub const LENS_DARKER: TextKey = TextKey::new("settings.colours.lens_darker");
pub const LENS_DARK_TEXT: TextKey = TextKey::new("settings.colours.lens_dark_text");
pub const LENS_LIGHT_TEXT: TextKey = TextKey::new("settings.colours.lens_light_text");

/// The glass switch as a step names it, whichever row turned it.
pub const GLASS_STYLE_STEP: TextKey = TextKey::new("settings.row.glass_style.step");
/// A style row `config.ini` narrows. The line: as `config.ini` writes it.
pub const GLASS_KEPT_OFF: TemplateKey<1> = TemplateKey::new("settings.reason.glass_kept_off", ["line"]);
pub const STYLE_SET_BESIDE_GLASS: TemplateKey<1> = TemplateKey::new("settings.reason.style_set_beside_glass", ["line"]);

/// What the rows glass reaches say while it is on.
pub const GLASS_COVERS_BOTH: TextKey = TextKey::new("settings.reason.glass_covers_both");
pub const GLASS_OWN_SURFACES: TextKey = TextKey::new("settings.reason.glass_own_surfaces");
pub const GLASS_LENS_ACCENT: TextKey = TextKey::new("settings.reason.glass_lens_accent");
pub const ONLY_THE_LENS: TextKey = TextKey::new("settings.reason.only_the_lens");

/// Why glass is solid now, and what would bring it back.
pub const SOLID_CONTRAST: TextKey = TextKey::new("settings.reason.solid_contrast");
pub const SOLID_TRANSPARENCY: TextKey = TextKey::new("settings.reason.solid_transparency");
pub const SOLID_SAVER: TextKey = TextKey::new("settings.reason.solid_saver");
pub const SOLID_REMOTE: TextKey = TextKey::new("settings.reason.solid_remote");
pub const SOLID_SOFTWARE: TextKey = TextKey::new("settings.reason.solid_software");
pub const SOLID_UNSUPPORTED: TextKey = TextKey::new("settings.reason.solid_unsupported");
pub const SOLID_SLOW: TextKey = TextKey::new("settings.reason.solid_slow");
pub const SOLID_UNREAD: TextKey = TextKey::new("settings.reason.solid_unread");
pub const SOLID_FAILED: TextKey = TextKey::new("settings.reason.solid_failed");
