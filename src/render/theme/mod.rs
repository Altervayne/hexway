//! The theme: the palette every surface draws from, the curated accents, the
//! derivation of a custom accent, and the guards that keep any palette
//! readable. Pure std with no windows-rs type, like `Color`, so `ui` draws with
//! it and `app` resolves settings into it.

// Submodules.
mod color_math;
mod derive;
mod guards;
mod object_colours;
mod palette;
mod presets;
#[cfg(test)]
mod theme_tests;

pub use color_math::Rgb8;
pub use derive::{AccentChoice, ThemeChoice};
pub use guards::{AccentRefusalKind, accent_verdict};
pub use object_colours::{OBJECT_COLOURS, label_colour_on, object_colour, object_tint};
pub use palette::{HOVER_VEIL_ON_PLATE, HOVER_VEIL_ON_SURFACE, Palette};
pub use presets::AccentPreset;
