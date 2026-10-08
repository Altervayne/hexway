//! The look: its vocabulary, the preset table every look default lives in, and
//! the key table both files are read through.

// Submodules.
mod accent;
mod look_keys;
mod preset;
mod setting_key;
mod start_keys;
mod vocabulary;

pub use look_keys::{AccentSetting, LookLayer};
pub use setting_key::SettingKey;
pub(in crate::config) use look_keys::{
    KEY_FORM, KEY_THICKNESS, KEY_WIDTH, LayerSource, SECTION_COLORS, SECTION_LOOK, SECTION_START,
    read_colors_section, read_look_section, read_thickness,
};
pub use start_keys::BandEntry;
pub(in crate::config) use start_keys::read_start_section;

pub use accent::{AccentSeed, CuratedAccent};
pub use vocabulary::{BarForm, BarStyle, BarWidth, Detail, Details, LookPreset};
pub(in crate::config) use vocabulary::parse_token;
