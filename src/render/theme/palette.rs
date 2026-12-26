//! The palette: every colour role the bar and Start draw with, as one value.
//! Roles are named for what they are used for, never for the colour they hold,
//! so a theme changes values and no drawing code. `Palette::CORRIDOR` is the
//! exact brand palette: Warm surfaces, the kept text, and the Corridor orange.
//! `Palette::CORRIDOR_LIGHT` is its light counterpart on Parchment, every
//! derived role written out as the derivation makes it.

// -- Crate Imports --
use super::color_math::{Rgb8, relative_luminance};
use super::logo_inks::LogoInks;
use super::written_inks::WrittenInks;
use crate::render::color::Color;

// ###########
// # Palette #
// ###########

/// Every colour role. Alpha roles are straight alpha: Direct2D brushes take it
/// on opaque and premultiplied targets alike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// The docked strip and every opaque surface's clear.
    pub surface_base: Color,
    /// Islands, console plates, and Start's panel.
    pub surface_raised: Color,
    /// Hover and held plates, and Start's icon and chip plates.
    pub surface_control: Color,
    pub surface_pressed: Color,
    /// The premium island gradient, top to bottom.
    pub raised_top: Color,
    pub raised_bottom: Color,
    /// The top inner edge of a premium round island.
    pub glass_lip: Color,
    pub meter_track: Color,
    pub meter_fill: Color,
    /// Hairlines, borders, and separators.
    pub stroke_subtle: Color,
    /// Console frames and the scroll thumb.
    pub stroke_strong: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    /// Placeholders and units.
    pub text_tertiary: Color,
    pub text_disabled: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_pressed: Color,
    /// Text drawn on an accent fill.
    pub on_accent: Color,
    /// Start's selection.
    pub accent_wash: Color,
    /// Start's pressed row.
    pub accent_wash_strong: Color,
    /// The wash behind the Start button's logo while Start is open.
    pub accent_open: Color,
    /// The alert colour every accent must stay clear of.
    pub status_critical: Color,
    /// A paused job's call: a calm blue, or a lavender beside a blue accent.
    pub status_paused: Color,
    /// A paused recording: the border strip, the bar's dot and its tag. A
    /// fixed amber on every surface and accent, apart from `status_paused`.
    pub recording_paused: Color,
    /// The active line under a window: the primary text, or the secondary text
    /// when the accent is too close to it in lightness.
    pub active_line: Color,
    pub shadow_key: Color,
    pub shadow_ambient: Color,
    pub texture_dot: Color,
    /// A hide mark's chip on the video timeline: the primary text over the
    /// bar, so a hide reads apart from a text span's control-coloured chip.
    pub hide_tint: Color,
    /// Start's tiles and chips at rest, hovered and pressed.
    pub plate_rest: Color,
    pub plate_hover: Color,
    pub plate_pressed: Color,
    /// Behind selected query text.
    pub text_selection: Color,
    /// The compositor's hover: a veil over content that lands on the hover
    /// colour at a fixed strength (`HOVER_VEIL_ON_SURFACE` over the base,
    /// `HOVER_VEIL_ON_PLATE` over a plate).
    pub hover_veil: Color,
    /// The veil under a dialog or sheet: the base surface, mostly opaque.
    pub scrim: Color,
    /// The logo's inks, derived from the accent as chosen.
    pub logo: LogoInks,
    /// What is written in the accent, the alert and the paused colours.
    pub written: WrittenInks,
}

const WARM_BASE: Color = Color::from_rgb8(0x15, 0x12, 0x0E);
const TEXT_PRIMARY: Color = Color::from_rgb8(0xE8, 0xE6, 0xE2);
const CORRIDOR_ORANGE: Color = Color::from_rgb8(0xF2, 0x8C, 0x28);
const RECORDING_PAUSED: Color = Color::from_rgb8(0xF5, 0xC5, 0x18);
const WHITE: Color = Color::from_rgb8(0xFF, 0xFF, 0xFF);
const BLACK: Color = Color::from_rgb8(0x00, 0x00, 0x00);

// The accent washes, as alphas over the accent.
pub(super) const ACCENT_WASH_ALPHA: f32 = 0.14;
pub(super) const ACCENT_OPEN_ALPHA: f32 = 0.18;
pub(super) const ACCENT_WASH_STRONG_ALPHA: f32 = 0.25;
pub(super) const TEXT_SELECTION_ALPHA: f32 = 0.35;

/// The hide chip's tint, as alphas over the primary text on each ground.
pub(super) const HIDE_TINT_ALPHA: f32 = 0.20;
pub(super) const HIDE_TINT_ALPHA_LIGHT: f32 = 0.18;

/// The hover veil's strength over the base surface and over a plate.
pub const HOVER_VEIL_ON_SURFACE: f32 = 0.075;
pub const HOVER_VEIL_ON_PLATE: f32 = 0.042;

/// What keeps a mark readable over any screen content: `surface_base` at
/// these behind a halo hairline's core and under a contrast plate's text,
/// and the accent at the last for the frame round a frozen screen. The
/// loupe's pixel grid is `surface_base` at the grid alpha.
pub const HALO_ALPHA: f32 = 0.60;
pub const PLATE_ALPHA: f32 = 0.86;
pub const FROZEN_MARK_ALPHA: f32 = 0.35;
pub const GRID_ALPHA: f32 = 0.35;

/// The dim over a frozen screen round what a capture would take:
/// `surface_base` at this.
pub const DIM_ALPHA: f32 = 0.55;

/// The band behind a picture tile's name: `surface_base` at this.
pub const TILE_SCRIM_ALPHA: f32 = 0.86;

/// The `scrim` role: `surface_base` at this, on either ground.
pub(super) const SCRIM_ALPHA: f32 = 0.72;

// The light ground's text, shadows and lip.
const LIGHT_TEXT_PRIMARY: Color = Color::from_rgb8(0x1F, 0x1B, 0x16);
const PARCHMENT_BASE: Color = Color::from_rgb8(0xEF, 0xEB, 0xE5);
const PARCHMENT_RAISED: Color = Color::from_rgb8(0xF7, 0xF4, 0xEF);
const CORRIDOR_LIGHT_ACCENT: Color = Color::from_rgb8(0xB0, 0x54, 0x0A);

impl Palette {
    /// The brand palette.
    pub const CORRIDOR: Palette = Palette {
        surface_base: WARM_BASE,
        surface_raised: Color::from_rgb8(0x1B, 0x17, 0x12),
        surface_control: Color::from_rgb8(0x26, 0x20, 0x19),
        surface_pressed: Color::from_rgb8(0x30, 0x28, 0x20),
        raised_top: Color::from_rgb8(0x1E, 0x19, 0x14),
        raised_bottom: Color::from_rgb8(0x17, 0x13, 0x0F),
        glass_lip: WHITE.with_alpha(0.05),
        meter_track: Color::from_rgb8(0x2A, 0x23, 0x1C),
        meter_fill: Color::from_rgb8(0x7D, 0x70, 0x64),
        stroke_subtle: Color::from_rgb8(0x3A, 0x31, 0x28),
        stroke_strong: Color::from_rgb8(0x54, 0x48, 0x3B),
        text_primary: TEXT_PRIMARY,
        text_secondary: Color::from_rgb8(0xB3, 0xAD, 0xA5),
        text_tertiary: Color::from_rgb8(0x95, 0x93, 0x8F),
        text_disabled: Color::from_rgb8(0x5E, 0x58, 0x51),
        accent: CORRIDOR_ORANGE,
        accent_hover: Color::from_rgb8(0xFF, 0x9F, 0x45),
        accent_pressed: Color::from_rgb8(0xC4, 0x6A, 0x12),
        on_accent: WARM_BASE,
        accent_wash: CORRIDOR_ORANGE.with_alpha(ACCENT_WASH_ALPHA),
        accent_wash_strong: CORRIDOR_ORANGE.with_alpha(ACCENT_WASH_STRONG_ALPHA),
        accent_open: CORRIDOR_ORANGE.with_alpha(ACCENT_OPEN_ALPHA),
        status_critical: Color::from_rgb8(0xE0, 0x53, 0x3B),
        status_paused: Color::from_rgb8(0x50, 0x83, 0xBD),
        recording_paused: RECORDING_PAUSED,
        active_line: TEXT_PRIMARY,
        shadow_key: BLACK.with_alpha(0.40),
        shadow_ambient: BLACK.with_alpha(0.30),
        texture_dot: TEXT_PRIMARY.with_alpha(0.035),
        hide_tint: TEXT_PRIMARY.with_alpha(HIDE_TINT_ALPHA),
        plate_rest: Color::from_rgb8(0x21, 0x1C, 0x16),
        plate_hover: Color::from_rgb8(0x2A, 0x23, 0x1C),
        plate_pressed: Color::from_rgb8(0x33, 0x2B, 0x22),
        text_selection: CORRIDOR_ORANGE.with_alpha(TEXT_SELECTION_ALPHA),
        // The base plus the step to the control colour, scaled up by the veil's
        // strength: `derive::hover_veil` computes it, and a test holds the two
        // together.
        hover_veil: Color::from_rgb8(0xF8, 0xCD, 0xA1),
        scrim: WARM_BASE.with_alpha(SCRIM_ALPHA),
        logo: LogoInks::CORRIDOR,
        written: WrittenInks::of(CORRIDOR_ORANGE, Color::from_rgb8(0xF2, 0x63, 0x4B), WARM_BASE, RECORDING_PAUSED),
    };

    /// The brand palette on the light ground: Parchment, the light text, the
    /// Corridor light accent, and the light shadows and lip.
    pub const CORRIDOR_LIGHT: Palette = Palette {
        surface_base: PARCHMENT_BASE,
        surface_raised: PARCHMENT_RAISED,
        surface_control: Color::from_rgb8(0xE6, 0xE0, 0xD7),
        surface_pressed: Color::from_rgb8(0xDA, 0xD2, 0xC6),
        raised_top: Color::from_rgb8(0xF9, 0xF7, 0xF3),
        raised_bottom: Color::from_rgb8(0xF5, 0xF1, 0xEB),
        glass_lip: WHITE.with_alpha(0.5),
        meter_track: Color::from_rgb8(0xE4, 0xDE, 0xD4),
        meter_fill: Color::from_rgb8(0x8D, 0x7A, 0x64),
        stroke_subtle: Color::from_rgb8(0xD3, 0xCA, 0xBD),
        stroke_strong: Color::from_rgb8(0xA8, 0x9C, 0x8C),
        text_primary: LIGHT_TEXT_PRIMARY,
        text_secondary: Color::from_rgb8(0x5C, 0x51, 0x42),
        text_tertiary: Color::from_rgb8(0x66, 0x59, 0x48),
        text_disabled: Color::from_rgb8(0xA9, 0x99, 0x85),
        accent: CORRIDOR_LIGHT_ACCENT,
        accent_hover: Color::from_rgb8(0x98, 0x48, 0x09),
        accent_pressed: Color::from_rgb8(0x80, 0x3D, 0x07),
        on_accent: PARCHMENT_RAISED,
        accent_wash: CORRIDOR_LIGHT_ACCENT.with_alpha(ACCENT_WASH_ALPHA),
        accent_wash_strong: CORRIDOR_LIGHT_ACCENT.with_alpha(ACCENT_WASH_STRONG_ALPHA),
        accent_open: CORRIDOR_LIGHT_ACCENT.with_alpha(ACCENT_OPEN_ALPHA),
        status_critical: Color::from_rgb8(0xCD, 0x3B, 0x21),
        status_paused: Color::from_rgb8(0x41, 0x72, 0xAB),
        recording_paused: RECORDING_PAUSED,
        active_line: LIGHT_TEXT_PRIMARY,
        shadow_key: BLACK.with_alpha(0.16),
        shadow_ambient: BLACK.with_alpha(0.10),
        texture_dot: LIGHT_TEXT_PRIMARY.with_alpha(0.035),
        hide_tint: LIGHT_TEXT_PRIMARY.with_alpha(HIDE_TINT_ALPHA_LIGHT),
        plate_rest: Color::from_rgb8(0xE8, 0xE3, 0xDA),
        plate_hover: Color::from_rgb8(0xE3, 0xDD, 0xD3),
        plate_pressed: Color::from_rgb8(0xDF, 0xD8, 0xCC),
        text_selection: CORRIDOR_LIGHT_ACCENT.with_alpha(TEXT_SELECTION_ALPHA),
        hover_veil: Color::from_rgb8(0x77, 0x58, 0x2A),
        scrim: PARCHMENT_BASE.with_alpha(SCRIM_ALPHA),
        logo: LogoInks {
            brackets: Color::from_rgb8(0xDD, 0x6B, 0x0D),
            bar: Color::from_rgb8(0xAC, 0x5C, 0x1A),
            motif: Color::from_rgb8(0xD9, 0x72, 0x0D),
            petal_near: Color::from_rgb8(0xA9, 0x59, 0x0A),
            petal_far: Color::from_rgb8(0x74, 0x3D, 0x07),
        },
        written: WrittenInks::of(
            Color::from_rgb8(0x9B, 0x49, 0x06),
            Color::from_rgb8(0xAF, 0x1E, 0x00),
            WHITE,
            Color::from_rgb8(0x84, 0x69, 0x01),
        ),
    };

    /// Whether the palette sits on a light ground: its text is darker than its
    /// base surface.
    pub fn is_light(&self) -> bool {
        let light = |color: Color| relative_luminance(Rgb8::from_color(color));
        light(self.text_primary) < light(self.surface_base)
    }
}
