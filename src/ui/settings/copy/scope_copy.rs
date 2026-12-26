//! The words that say which bar a setting is for: the band over the selected
//! screen's rows and its action, an inheriting row's first option and its
//! help while the screen has a value of its own, the step that takes that
//! value out, and the note on a general row that some screen does not follow.

// -- Crate Imports --
use crate::locale::{PluralKey, TemplateKey, TextKey};

// The band over the selected screen's rows, and its action.
pub const SCOPE_THIS_SCREEN: TemplateKey<1> =
    TemplateKey::new("settings.scope.this_screen", ["number"]);
pub const SCOPE_THIS_SCREEN_NAMED: TemplateKey<2> =
    TemplateKey::new("settings.scope.this_screen_named", ["number", "name"]);
pub const SCOPE_CHANGE: TextKey = TextKey::new("settings.scope.change");

/// An inheriting row's first option, naming the general value.
pub const GENERAL_VALUE: TemplateKey<1> =
    TemplateKey::new("settings.choice.general_value", ["value"]);

// An inheriting row's help while the screen has a value of its own.
pub const HELP_OWN_SIZE: TemplateKey<1> =
    TemplateKey::new("settings.help.screen_own_size", ["value"]);
pub const HELP_OWN_FORM: TemplateKey<1> =
    TemplateKey::new("settings.help.screen_own_form", ["value"]);
pub const HELP_OWN_WINDOWS: TemplateKey<1> =
    TemplateKey::new("settings.help.screen_own_windows", ["value"]);
pub const HELP_OWN_ALIGNMENT: TemplateKey<1> =
    TemplateKey::new("settings.help.screen_own_alignment", ["value"]);

/// A screen's own value taken out, so the general one applies.
pub const STEP_SCREEN_GENERAL: TemplateKey<2> =
    TemplateKey::new("settings.step.screen_general", ["setting", "number"]);

// The note before a general row's help when screens keep their own value;
// its action names the Screens page.
pub const NOTE_OWN_SIZE: PluralKey<1> = PluralKey::new("settings.note.own_size", ["screens"]);
pub const NOTE_OWN_FORM: PluralKey<1> = PluralKey::new("settings.note.own_form", ["screens"]);
/// That form among what stays over a preset, in the Preset row's list.
pub const PRESET_FORM_ON: TemplateKey<1> = TemplateKey::new("settings.row.preset.form_on", ["screens"]);
