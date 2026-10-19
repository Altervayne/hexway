//! A layer uncovered from one edge to the opposite one: its rectangle clip
//! grows across it while its content holds still, so a painted stroke is
//! drawn on as the clip passes. It runs once, when the layer is made; a
//! layer made again starts over. With animations off it shows whole at once;
//! a reduced motion keeps the real time, since what it shows measures a wait.

// -- Windows Imports --
use windows::Win32::Graphics::DirectComposition::{IDCompositionDevice, IDCompositionRectangleClip};

// -- Crate Imports --
use super::animation::animate_property;
use super::motion::{MotionScale, Timing};
use super::realized::Placement;
use crate::render::Error;

/// The edge a reveal starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealEdge {
    Left,
    Top,
    Right,
    Bottom,
}

/// Grow `clip` across `placement` from `from` over `timing`.
pub(super) fn uncover(
    device: &IDCompositionDevice,
    clip: &IDCompositionRectangleClip,
    placement: Placement,
    from: RevealEdge,
    timing: Timing,
    motion_scale: MotionScale,
) -> Result<(), Error> {
    let timing = match motion_scale {
        MotionScale::Off => motion_scale.apply(timing),
        MotionScale::Full | MotionScale::Reduced => timing,
    };
    let (width, height) = (placement.width, placement.height);
    // SAFETY: setters on a live clip of this thread's composition device.
    unsafe {
        match from {
            RevealEdge::Left => animate_property(
                device,
                0.0,
                width,
                timing,
                |value| clip.SetRight2(value),
                |animation| clip.SetRight(animation),
            ),
            RevealEdge::Top => animate_property(
                device,
                0.0,
                height,
                timing,
                |value| clip.SetBottom2(value),
                |animation| clip.SetBottom(animation),
            ),
            RevealEdge::Right => animate_property(
                device,
                width,
                0.0,
                timing,
                |value| clip.SetLeft2(value),
                |animation| clip.SetLeft(animation),
            ),
            RevealEdge::Bottom => animate_property(
                device,
                height,
                0.0,
                timing,
                |value| clip.SetTop2(value),
                |animation| clip.SetTop(animation),
            ),
        }
    }
}
