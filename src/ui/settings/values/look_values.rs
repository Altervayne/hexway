//! The look page's option tables and the values read from them: the bar's
//! thickness, motion and styles, the surface families, and the preset names.

// -- Crate Imports --
use super::super::copy;
use super::super::model::SettingsModel;
use super::position;
use crate::config::{BarStyle, LookPreset, MotionSetting, SurfaceFamilyToken};
use crate::locale::TextKey;

pub(super) const THICKNESSES: [u32; 3] = [32, 40, 48];
pub(super) const MOTIONS: [MotionSetting; 3] = [
    MotionSetting::FollowWindows,
    MotionSetting::Reduced,
    MotionSetting::Off,
];
pub(super) const STYLES: [BarStyle; 2] = [BarStyle::Premium, BarStyle::Console];
pub(super) const FAMILIES: [SurfaceFamilyToken; 3] = [
    SurfaceFamilyToken::Warm,
    SurfaceFamilyToken::Graphite,
    SurfaceFamilyToken::Void,
];

/// The thickness, when it is none of the three the row offers.
pub(in crate::ui) fn custom_thickness(model: &SettingsModel) -> Option<u32> {
    let thickness = model.settings.look.thickness_logical_pixels.round() as u32;
    (!THICKNESSES.contains(&thickness)).then_some(thickness)
}

/// A built-in preset's name, as the preset row offers it.
pub(in crate::ui) fn preset_choice_name(preset: LookPreset) -> TextKey {
    let index = position(&LookPreset::ALL, &preset).unwrap_or(0);
    copy::PRESET_CHOICES[index]
}
