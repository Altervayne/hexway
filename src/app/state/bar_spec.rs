//! What a bar is built to, and what changing it costs. A bar's spec is its edge,
//! its form, and its band's cross-axis size; comparing two specs says whether
//! the bar re-docks (a new edge or band: one reflow on the same registration),
//! swaps its surface's alpha (a new form: no reflow at all), or re-lays its
//! content. Pure, so every row of that table is tested without a window.

// -- Crate Imports --
use crate::config::{BarForm, DockEdge, EffectiveBar};
use crate::render::SurfaceOpacity;
use crate::ui::band_thickness;

// ############
// # Bar spec #
// ############

/// One bar's shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BarSpec {
    pub(super) edge: DockEdge,
    pub(super) form: BarForm,
    /// The band's cross-axis size in DIPs: the thickness of a top or bottom bar,
    /// the width class of a left or right one. The same for both forms.
    pub(super) band_thickness_logical: f32,
}

impl BarSpec {
    pub(super) fn from_effective(bar: &EffectiveBar) -> BarSpec {
        BarSpec {
            edge: bar.edge,
            form: bar.form,
            band_thickness_logical: band_thickness(
                bar.edge,
                bar.thickness_logical_pixels,
                bar.width,
            ),
        }
    }

    /// The surface a form draws on.
    pub(super) fn opacity(self) -> SurfaceOpacity {
        match self.form {
            BarForm::Docked => SurfaceOpacity::Opaque,
            BarForm::Islands => SurfaceOpacity::Translucent,
        }
    }
}

// ##############
// # Bar change #
// ##############

/// What moving a bar from one spec to another takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BarChange {
    /// The reservation moves: a new edge or band, re-asserted on the same
    /// registration.
    pub(super) redock: bool,
    /// The surface swaps to this alpha.
    pub(super) opacity: Option<SurfaceOpacity>,
    /// The content re-lays for a new orientation or form.
    pub(super) restyle: bool,
}

impl BarChange {
    /// Whether anything about the bar changes.
    pub(super) fn is_any(self) -> bool {
        self.redock || self.opacity.is_some() || self.restyle
    }
}

/// What moving from `old` to `new` takes.
pub(super) fn classify_bar_change(old: BarSpec, new: BarSpec) -> BarChange {
    BarChange {
        redock: old.edge != new.edge || old.band_thickness_logical != new.band_thickness_logical,
        opacity: (old.opacity() != new.opacity()).then_some(new.opacity()),
        restyle: old.edge != new.edge || old.form != new.form,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarChange, BarSpec, classify_bar_change};
    use crate::config::{BarForm, DockEdge};
    use crate::render::SurfaceOpacity;

    fn spec(edge: DockEdge, form: BarForm, band: f32) -> BarSpec {
        BarSpec {
            edge,
            form,
            band_thickness_logical: band,
        }
    }

    #[test]
    fn every_switch_costs_what_its_row_says() {
        let docked = spec(DockEdge::Bottom, BarForm::Docked, 48.0);
        let cases = [
            // Nothing.
            (docked, (false, None, false)),
            // Form at the same density: a surface swap, no reflow.
            (
                spec(DockEdge::Bottom, BarForm::Islands, 48.0),
                (false, Some(SurfaceOpacity::Translucent), true),
            ),
            // Density: one reflow.
            (
                spec(DockEdge::Bottom, BarForm::Docked, 40.0),
                (true, None, false),
            ),
            // Edge: one reflow on the same registration, and a new orientation.
            (
                spec(DockEdge::Left, BarForm::Docked, 56.0),
                (true, None, true),
            ),
            (
                spec(DockEdge::Top, BarForm::Docked, 48.0),
                (true, None, true),
            ),
        ];
        for (new, (redock, opacity, restyle)) in cases {
            assert_eq!(
                classify_bar_change(docked, new),
                BarChange {
                    redock,
                    opacity,
                    restyle
                },
                "{new:?}"
            );
        }
        assert!(!classify_bar_change(docked, docked).is_any());
    }

    #[test]
    fn a_form_sets_its_surface_opacity() {
        assert_eq!(
            spec(DockEdge::Top, BarForm::Docked, 48.0).opacity(),
            SurfaceOpacity::Opaque
        );
        assert_eq!(
            spec(DockEdge::Top, BarForm::Islands, 48.0).opacity(),
            SurfaceOpacity::Translucent
        );
    }
}
