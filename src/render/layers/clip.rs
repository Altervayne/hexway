//! A layer's rounded rectangle clip, holder-local since the holder carries the
//! layer's place: where each edge runs on one settle, as a value, then set on
//! the clip. A fresh rectangle clip is unbounded on every edge, so a layer made
//! pins its left and top edges at 0; a layer already made leaves them alone, so
//! a reveal still running from the right or the bottom keeps its course.

// -- Windows Imports --
use windows::Win32::Graphics::DirectComposition::{IDCompositionDevice, IDCompositionRectangleClip};

// -- Crate Imports --
use super::animation::animate_property;
use super::motion::{Easing, Timing};
use super::realized::Placement;
use crate::render::Error;
use crate::render::render_context::draw_error;

/// One edge's run, from where it starts to where it rests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EdgeRun {
    pub(super) from: f32,
    pub(super) to: f32,
    pub(super) timing: Timing,
}

impl EdgeRun {
    /// An edge set at once to `to`.
    pub(super) fn at(to: f32) -> EdgeRun {
        EdgeRun {
            from: to,
            to,
            timing: Timing::new(0, Easing::Linear),
        }
    }
}

/// Where a layer's clip runs on one settle: an edge at `None` is left as it
/// is, and every corner rounds by `radius`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ClipEdges {
    pub(super) left: Option<EdgeRun>,
    pub(super) top: Option<EdgeRun>,
    pub(super) right: EdgeRun,
    pub(super) bottom: EdgeRun,
    pub(super) radius: f32,
}

impl ClipEdges {
    /// The clip of a layer settling at `placement`, its size running from
    /// `start` over `timing`.
    pub(super) fn settling(
        placement: Placement,
        (start_width, start_height): (f32, f32),
        timing: Timing,
        created: bool,
    ) -> ClipEdges {
        let pinned = created.then(|| EdgeRun::at(0.0));
        ClipEdges {
            left: pinned,
            top: pinned,
            right: EdgeRun {
                from: start_width,
                to: placement.width,
                timing,
            },
            bottom: EdgeRun {
                from: start_height,
                to: placement.height,
                timing,
            },
            radius: placement.radius,
        }
    }

    /// Set every edge that runs, and the corner radius, on `clip`.
    pub(super) fn apply(
        &self,
        device: &IDCompositionDevice,
        clip: &IDCompositionRectangleClip,
    ) -> Result<(), Error> {
        // SAFETY: setters on a live clip of this thread's composition device.
        unsafe {
            if let Some(left) = self.left {
                animate_property(
                    device,
                    left.from,
                    left.to,
                    left.timing,
                    |value| clip.SetLeft2(value),
                    |animation| clip.SetLeft(animation),
                )?;
            }
            if let Some(top) = self.top {
                animate_property(
                    device,
                    top.from,
                    top.to,
                    top.timing,
                    |value| clip.SetTop2(value),
                    |animation| clip.SetTop(animation),
                )?;
            }
            animate_property(
                device,
                self.right.from,
                self.right.to,
                self.right.timing,
                |value| clip.SetRight2(value),
                |animation| clip.SetRight(animation),
            )?;
            animate_property(
                device,
                self.bottom.from,
                self.bottom.to,
                self.bottom.timing,
                |value| clip.SetBottom2(value),
                |animation| clip.SetBottom(animation),
            )?;
            set_corner_radius(clip, self.radius)
        }
    }
}

/// Round every corner of a clip by `radius` pixels.
unsafe fn set_corner_radius(clip: &IDCompositionRectangleClip, radius: f32) -> Result<(), Error> {
    // SAFETY: setters on a live clip of this thread's composition device.
    unsafe {
        clip.SetTopLeftRadiusX2(radius).map_err(draw_error)?;
        clip.SetTopLeftRadiusY2(radius).map_err(draw_error)?;
        clip.SetTopRightRadiusX2(radius).map_err(draw_error)?;
        clip.SetTopRightRadiusY2(radius).map_err(draw_error)?;
        clip.SetBottomLeftRadiusX2(radius).map_err(draw_error)?;
        clip.SetBottomLeftRadiusY2(radius).map_err(draw_error)?;
        clip.SetBottomRightRadiusX2(radius).map_err(draw_error)?;
        clip.SetBottomRightRadiusY2(radius).map_err(draw_error)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ClipEdges, EdgeRun};
    use crate::render::layers::motion::{Easing, Timing};
    use crate::render::layers::realized::Placement;

    const PILL: Placement = Placement {
        x: 30.0,
        y: 40.0,
        width: 88.0,
        height: 28.0,
        radius: 14.0,
    };

    /// Where each edge rests: left, top, right, bottom.
    fn resting(edges: ClipEdges) -> (Option<f32>, Option<f32>, f32, f32) {
        let to = |run: Option<EdgeRun>| run.map(|run| run.to);
        (to(edges.left), to(edges.top), edges.right.to, edges.bottom.to)
    }

    #[test]
    fn a_made_layer_s_clip_covers_the_whole_layer_with_every_corner_rounded() {
        let glide = Timing::new(150, Easing::Decelerate);
        for (start, timing) in [((88.0, 28.0), Timing::new(0, Easing::Linear)), ((88.0, 0.0), glide)] {
            let edges = ClipEdges::settling(PILL, start, timing, true);
            assert_eq!(resting(edges), (Some(0.0), Some(0.0), 88.0, 28.0), "{start:?}");
            assert_eq!((edges.left, edges.top), (Some(EdgeRun::at(0.0)), Some(EdgeRun::at(0.0))));
            assert_eq!(edges.radius, 14.0);
        }
    }

    #[test]
    fn a_layer_already_made_moves_its_right_and_bottom_edges_only() {
        let glide = Timing::new(150, Easing::Decelerate);
        let edges = ClipEdges::settling(PILL, (60.0, 20.0), glide, false);
        assert_eq!(resting(edges), (None, None, 88.0, 28.0));
        assert_eq!(edges.right, EdgeRun { from: 60.0, to: 88.0, timing: glide });
        assert_eq!(edges.bottom, EdgeRun { from: 20.0, to: 28.0, timing: glide });
        assert_eq!(edges.radius, 14.0);
    }
}
