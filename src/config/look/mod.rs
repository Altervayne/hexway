//! The look: its vocabulary, the preset table every look default lives in, and
//! the key table both files are read through.

// Submodules.
mod accent;
mod details;
mod look_keys;
mod preset;
mod region_keys;
mod setting_key;
mod start_keys;
mod status_keys;
mod vocabulary;

pub use look_keys::{AccentSetting, LookLayer};
pub use setting_key::SettingKey;
pub(in crate::config) use look_keys::{
    KEY_FORM, KEY_THICKNESS, KEY_WIDTH, LayerSource, SECTION_COLORS, SECTION_LOOK, SECTION_START,
    read_colors_section, read_look_section, read_thickness,
};
pub use region_keys::LanguageSetting;
pub(in crate::config) use region_keys::{SECTION_REGION, read_region_section};
pub use start_keys::BandEntry;
pub(in crate::config) use start_keys::read_start_section;
pub(in crate::config) use status_keys::{
    SECTION_CLOCK, SECTION_MONITORING, read_clock_section, read_monitoring_section,
};

pub use accent::{AccentSeed, CuratedAccent};
pub use details::{Detail, Details};
pub use vocabulary::{BarForm, BarStyle, BarWidth, LookPreset, MotionSetting};
pub(in crate::config) use vocabulary::{parse_token, token_of};
