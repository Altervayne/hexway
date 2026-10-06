//! Whether a surface is opaque or translucent, and the one mapping from that to
//! every setting that must agree with it: the composition surface's alpha, the
//! Direct2D target's alpha, the clear, and the text antialiasing. A mismatch
//! between any two still compiles and draws wrong, so they are never chosen
//! one by one.

// ###################
// # Surface opacity #
// ###################

/// How a surface composes with what is behind its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceOpacity {
    /// Every pixel is drawn: a docked bar and the hub.
    Opaque,
    /// The clear is transparent and only drawn pixels show: islands.
    Translucent,
}

/// What an opacity decides, as plain values the surface translates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct OpacitySettings {
    /// Premultiplied alpha on the composition surface and the Direct2D target;
    /// otherwise both ignore alpha.
    pub(super) premultiplied_alpha: bool,
    /// The frame clears to nothing; otherwise to the palette's base surface.
    pub(super) transparent_clear: bool,
    /// Grayscale text; otherwise ClearType, which needs an opaque background
    /// under every glyph.
    pub(super) grayscale_text: bool,
}

impl SurfaceOpacity {
    pub(super) fn settings(self) -> OpacitySettings {
        match self {
            SurfaceOpacity::Opaque => OpacitySettings {
                premultiplied_alpha: false,
                transparent_clear: false,
                grayscale_text: false,
            },
            SurfaceOpacity::Translucent => OpacitySettings {
                premultiplied_alpha: true,
                transparent_clear: true,
                grayscale_text: true,
            },
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OpacitySettings, SurfaceOpacity};

    #[test]
    fn each_opacity_sets_alpha_clear_and_text_together() {
        assert_eq!(
            SurfaceOpacity::Opaque.settings(),
            OpacitySettings {
                premultiplied_alpha: false,
                transparent_clear: false,
                grayscale_text: false,
            }
        );
        assert_eq!(
            SurfaceOpacity::Translucent.settings(),
            OpacitySettings {
                premultiplied_alpha: true,
                transparent_clear: true,
                grayscale_text: true,
            }
        );
    }
}
