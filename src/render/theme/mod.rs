//! The theme: the palette every surface draws from, the curated accents, the
//! derivation of a custom accent, and the guards that keep any palette
//! readable. Pure std with no windows-rs type, like `Color`, so `ui` draws with
//! it and `app` resolves settings into it.

// Submodules.
mod color_math;
#[cfg(test)]
mod colour_exact_tests;
mod colour_formats;
mod colour_parse;
#[cfg(test)]
mod colour_tests;
#[cfg(test)]
mod dark_snapshot_tests;
mod derive;
mod ground;
mod guards;
pub mod ink_colours;
#[cfg(test)]
mod light_tests;
mod logo_inks;
#[cfg(test)]
mod logo_inks_tests;
mod object_colours;
mod palette;
#[cfg(test)]
mod paused_tests;
mod presets;
mod surfaces;
#[cfg(test)]
mod theme_tests;

pub use color_math::{Hsl, Rgb8, contrast_ratio};
pub use colour_formats::{Colour, ColourFormat, OPAQUE};
pub use colour_parse::parse_colour;
pub use derive::{AccentChoice, ThemeChoice};
pub use ground::Ground;
pub use logo_inks::LogoInks;
#[cfg(test)]
use guards::accent_verdict;
pub use guards::{
    AccentRefusalKind, CheckKind, accent_suggestions, accent_verdict_on, check_theme, choice_verdict,
};
pub use surfaces::{
    SURFACE_CHROMA, SURFACE_LIGHTNESS, SurfaceChoice, SurfaceFamily, TEXT_CHROMA, TEXT_LIGHTNESS,
    clamp_surface_seed, clamp_text_seed,
};
pub use object_colours::{OBJECT_COLOURS, label_colour_on, object_colour, object_tint};
pub use palette::{DIM_ALPHA, FROZEN_MARK_ALPHA, GRID_ALPHA, HALO_ALPHA, HOVER_VEIL_ON_PLATE, HOVER_VEIL_ON_SURFACE, PLATE_ALPHA, Palette, TILE_SCRIM_ALPHA};
pub use presets::AccentPreset;
