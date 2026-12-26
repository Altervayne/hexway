//! The look: its vocabulary, the preset table every look default lives in, and
//! the key table both files are read through.

// Submodules.
mod accent;
mod colors;
mod details;
mod dock_keys;
mod glass_keys;
mod light_colors;
mod look_keys;
mod look_readers;
mod preset;
mod region_keys;
mod setting_key;
mod setting_key_place;
mod side_items;
mod start_button;
mod start_keys;
mod status_keys;
mod user_preset;
mod vocabulary;

pub use look_keys::{AccentSetting, LookLayer};
pub use setting_key::SettingKey;
pub(in crate::config) use look_keys::{
    KEY_BAND, KEY_FORM, KEY_THICKNESS, KEY_WIDTH, LayerSource, SECTION_COLORS, SECTION_LOOK, SECTION_START,
};
pub(in crate::config) use look_readers::{read_colors_section, read_look_section, read_thickness};
pub(in crate::config) use preset::PresetRow;
pub(in crate::config) use user_preset::{PRESET_PREFIX, read_user_presets};
pub use region_keys::LanguageSetting;
pub(in crate::config) use region_keys::{SECTION_REGION, read_region_section};
pub(in crate::config) use colors::ColourSeeds;
pub use colors::{
    HexColour, SurfaceFamilyToken, SurfaceSetting, object_colours_text, with_object_colour,
};
pub use light_colors::{ColourMode, GroundToken, LightFamilyToken, LightSurfaceSetting};
pub use start_button::{StartButtonLook, StartButtonMode, StartButtonSearch};
pub use user_preset::{UserPreset, delete_preset, preset_entries, rename_preset, save_preset};
pub use side_items::{ICON_ROW_CAP, PanelSide, SIDE_ITEMS_CAP, SideItem};
pub use start_keys::BandEntry;
pub(in crate::config) use start_keys::read_start_section;
pub(in crate::config) use status_keys::{
    SECTION_CLOCK, SECTION_MONITORING, read_clock_section, read_monitoring_section,
};

pub use accent::{AccentSeed, CuratedAccent};
pub use details::{Detail, Details};
pub use dock_keys::{DockRoom, DockStart, EffectiveDock};
pub use glass_keys::{EffectiveGlass, LookStyle, MaterialToken};
pub(in crate::config) use dock_keys::{SECTION_DOCK, read_dock_section};
pub use vocabulary::{BarForm, BarStyle, BarWidth, LookPreset, MotionSetting};
pub(in crate::config) use vocabulary::{parse_token, token_of};
