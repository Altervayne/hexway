//! Where a motion set by hand ends, kept apart from the window's surface.

// -- Windows Imports --
use windows::Win32::Graphics::DirectComposition::{IDCompositionDevice, IDCompositionEffectGroup, IDCompositionTranslateTransform};

// -- Crate Imports --
use super::set_stand;

/// Where a slide set by hand comes to rest, for whoever ends it without the
/// surface at hand.
pub(in crate::render) struct Landing {
    pub(super) device: IDCompositionDevice,
    pub(super) effect: IDCompositionEffectGroup,
    pub(super) translate: IDCompositionTranslateTransform,
    pub(super) rest: (f32, (f32, f32)),
}

impl Landing {
    /// The opacity, and the offset in device pixels.
    pub(in crate::render) fn rest(&self) -> (f32, (f32, f32)) {
        self.rest
    }

    /// Set the content there and commit. On a lost device nothing is set, and
    /// nothing shows.
    pub(in crate::render) fn land(&self) {
        let _ = set_stand(&self.effect, &self.translate, self.rest);
        // SAFETY: a commit on this thread's composition device.
        let _ = unsafe { self.device.Commit() };
    }
}
