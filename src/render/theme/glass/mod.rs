//! Glass: the materials as pure colour. The solver finds the tint each kind of
//! surface needs for its text to hold over anything; the palettes are what
//! every surface draws with, standing on the material's opaque colours.

// Submodules.
mod bar;
mod calls;
#[cfg(test)]
mod bar_tests;
mod colour;
mod finish;
mod palettes;
mod solver;
#[cfg(test)]
mod glass_tests;

pub use bar::{CallShares, GlassBar, glass_bar};
pub use palettes::{GlassPalettes, glass_accent_verdict, glass_palettes};
pub use solver::{GlassMaterial, glass_lens};
