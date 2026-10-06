//! The look: its vocabulary, the preset table every look default lives in, and
//! the key table both files are read through.

// Submodules.
mod accent;
mod look_keys;
mod preset;
mod vocabulary;

pub use look_keys::{AccentSetting, LookKey, LookLayer};
pub(in crate::config) use look_keys::{
    KEY_FORM, KEY_THICKNESS, KEY_WIDTH, LayerSource, SECTION_COLORS, SECTION_LOOK,
    read_colors_section, read_look_section, read_thickness,
};

pub use accent::{AccentSeed, CuratedAccent};
#[cfg(test)]
pub use vocabulary::Detail;
pub use vocabulary::{BarForm, BarStyle, BarWidth, Details, LookPreset};
