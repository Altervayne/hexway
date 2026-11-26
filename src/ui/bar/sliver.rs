//! Drawing the docked Show desktop sliver in the bar's far corner: its rule
//! at rest, and under the pointer the hover colour the veil lands on, or the
//! pressed plate's, over the whole sliver, as Windows' own corner lights.

// -- Crate Imports --
use super::spec::Orientation;
use crate::render::theme::{HOVER_VEIL_ON_SURFACE, Palette};
use crate::render::{Error as RenderError, LogicalRect, RenderContext};

/// How the pointer holds the Show desktop sliver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SliverTone {
    Rest,
    Hovered,
    Pressed,
}

impl SliverTone {
    /// The tone while the pointer is `hovered` on the sliver and a press on
    /// it is held or not: a press slid off it shows at rest.
    pub(super) fn of(hovered: bool, pressed: bool) -> SliverTone {
        match (hovered, pressed) {
            (true, true) => SliverTone::Pressed,
            (true, false) => SliverTone::Hovered,
            (false, _) => SliverTone::Rest,
        }
    }
}

/// The sliver's fill for `tone`, then its mark: a device pixel rule 4 DIP in
/// from the sliver's start, 24 long and centred across the band.
pub(super) fn draw_sliver(
    context: &mut RenderContext<'_>,
    sliver: LogicalRect,
    (orientation, tone): (Orientation, SliverTone),
    palette: &Palette,
) -> Result<(), RenderError> {
    match tone {
        SliverTone::Rest => {}
        SliverTone::Hovered => context.fill_rect(sliver, palette.hover_veil.with_alpha(HOVER_VEIL_ON_SURFACE))?,
        SliverTone::Pressed => context.fill_rect(sliver, palette.surface_pressed)?,
    }
    let pixel = context.dpi_scale().device_pixel();
    let rule = match orientation {
        Orientation::Horizontal => {
            let middle = (sliver.top + sliver.bottom) / 2.0;
            let half = (sliver.height() / 2.0 - 8.0).clamp(0.0, 12.0);
            LogicalRect {
                left: sliver.left + 4.0,
                top: middle - half,
                right: sliver.left + 4.0 + pixel,
                bottom: middle + half,
            }
        }
        Orientation::Vertical => {
            let middle = (sliver.left + sliver.right) / 2.0;
            LogicalRect {
                left: middle - 12.0,
                top: sliver.top + 4.0,
                right: middle + 12.0,
                bottom: sliver.top + 4.0 + pixel,
            }
        }
    };
    context.fill_rect(rule, palette.stroke_subtle)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::SliverTone;

    #[test]
    fn a_press_shows_only_while_the_pointer_stays_on_the_sliver() {
        assert_eq!(SliverTone::of(true, true), SliverTone::Pressed);
        assert_eq!(SliverTone::of(true, false), SliverTone::Hovered);
        assert_eq!(SliverTone::of(false, true), SliverTone::Rest, "slid off: at rest");
        assert_eq!(SliverTone::of(false, false), SliverTone::Rest);
    }
}
