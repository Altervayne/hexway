//! The look page's option tables and the values read from them: the bar's
//! thickness and motion, and the preset names. The surface families are the
//! surfaces row's own (`colours`), the styles the style rows' (`style_rows`).

// -- Crate Imports --
use super::super::copy;
use super::super::model::SettingsModel;
use super::position;
use crate::config::{LookPreset, MotionSetting};
use crate::locale::TextKey;

pub(super) const THICKNESSES: [u32; 3] = [32, 40, 48];
pub(super) const MOTIONS: [MotionSetting; 3] = [
    MotionSetting::FollowWindows,
    MotionSetting::Reduced,
    MotionSetting::Off,
];

/// The thickness, when it is none of the three the row offers.
pub(in crate::ui) fn custom_thickness(model: &SettingsModel) -> Option<u32> {
    let thickness = model.settings.look.thickness_logical_pixels.round() as u32;
    (!THICKNESSES.contains(&thickness)).then_some(thickness)
}

/// A built-in preset's name, as the preset row offers it.
pub(in crate::ui) fn preset_choice_name(preset: LookPreset) -> TextKey {
    let index = position(&LookPreset::ALL, &preset.offered()).unwrap_or(0);
    copy::PRESET_CHOICES[index]
}
