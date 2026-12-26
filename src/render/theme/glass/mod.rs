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
mod panel;
mod solved;
mod solver;
mod written;
#[cfg(test)]
mod glass_tests;
#[cfg(test)]
mod small_surface_tests;

pub use bar::{CallShares, GlassBar, GlassCalls, glass_bar};
pub use finish::GlassFinish;
pub use palettes::{GlassPalettes, glass_accent, glass_accent_verdict, glass_palettes};
pub use panel::{GlassPanel, glass_panel};
pub use solved::glass_lens;
pub use solver::GlassMaterial;
pub(super) use written::{on_critical, read_on_grounds, washed};
