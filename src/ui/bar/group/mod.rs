//! The centred group's motion: what holds it still and when a change to its
//! buttons lands (`hold`), and the glide that takes it there (`glide`).

// Submodules.
mod glide;
mod glide_parts;
mod hold;
#[cfg(test)]
mod hold_tests;

/// Both halves of the group's motion, as one bar keeps them.
#[derive(Debug, Default)]
pub(super) struct GroupMotion {
    hold: hold::GroupHold,
    glide: glide::GroupGlide,
}
