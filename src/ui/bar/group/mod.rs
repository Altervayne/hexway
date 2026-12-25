//! The window list's motion: what holds it still while buttons are dragged
//! (`hold`), and the glide that takes a centred group where it lands
//! (`glide`).

// Submodules.
mod glide;
mod glide_parts;
mod glide_steps;
mod hold;
#[cfg(test)]
mod hold_tests;

/// The group's glide, as one bar keeps it.
#[derive(Debug, Default)]
pub(super) struct GroupMotion {
    glide: glide::GroupGlide,
}
