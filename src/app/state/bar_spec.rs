//! What a bar is built to, and what changing it costs. A bar's spec is its edge,
//! its form, its look, and its band's cross-axis size; comparing two specs says
//! whether the bar re-docks (a new edge or band: one reflow on the same
//! registration), swaps its surface's alpha (a new form: no reflow at all), or
//! re-lays its content. Pure, so every row of that table is tested without a
//! window.

// -- Crate Imports --
use crate::config::{
    BarForm, BarLineup, BarStyle, BarWidth, Details, DockEdge, EffectiveBar, EffectiveSettings, StatusIcon, StatusIcons,
    WindowScope,
};
use crate::render::SurfaceOpacity;
use crate::ui::{BarSpec as UiBarSpec, band_thickness};

// ############
// # Bar spec #
// ############

/// One bar's shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BarSpec {
    pub(super) edge: DockEdge,
    pub(super) form: BarForm,
    pub(super) style: BarStyle,
    pub(super) details: Details,
    pub(super) thickness_logical_pixels: f32,
    pub(super) width: BarWidth,
    pub(super) clock_seconds: bool,
    /// The band's cross-axis size in DIPs: the thickness of a top or bottom bar,
    /// the width class of a left or right one. The same for both forms.
    pub(super) band_thickness_logical: f32,
    /// What the bar shows, which windows it lists, and whether it is the main
    /// screen's.
    pub(super) lineup: BarLineup,
    pub(super) window_scope: WindowScope,
    pub(super) is_main: bool,
    /// The media controls show the title when there is room.
    pub(super) media_titles: bool,
    /// The icons the status cluster shows.
    pub(super) status_icons: StatusIcons,
}

/// The icons the status cluster shows of the `wanted` ones: the battery only
/// when the machine has one, and the volume when none would be left, so the
/// cluster is never empty.
pub(super) fn shown_icons(wanted: StatusIcons, battery: bool) -> StatusIcons {
    let shown = if battery { wanted } else { wanted.without(StatusIcon::Battery) };
    if shown.is_empty() { StatusIcons::NONE.with(StatusIcon::Volume) } else { shown }
}

impl BarSpec {
    /// A bar's spec from its own keys and what every bar shares, on a
    /// machine with a `battery` or not.
    pub(super) fn from_effective(bar: &EffectiveBar, settings: &EffectiveSettings, battery: bool) -> BarSpec {
        let look = &settings.look;
        BarSpec {
            edge: bar.edge,
            form: bar.form,
            style: look.bar_style,
            details: look.details,
            thickness_logical_pixels: bar.thickness_logical_pixels,
            width: bar.width,
            clock_seconds: look.clock_seconds,
            band_thickness_logical: band_thickness(
                bar.edge,
                bar.thickness_logical_pixels,
                bar.width,
            ),
            lineup: bar.lineup,
            window_scope: bar.window_scope,
            is_main: bar.is_main,
            media_titles: settings.media.titles,
            status_icons: shown_icons(settings.quick_settings.icons, battery),
        }
    }

    /// What the bar's content is laid out and drawn to.
    pub(super) fn ui_spec(self) -> UiBarSpec {
        UiBarSpec {
            edge: self.edge,
            form: self.form,
            aesthetic: self.style,
            thickness: self.thickness_logical_pixels,
            vertical_width: self.width,
            details: self.details,
            clock_seconds: self.clock_seconds,
            lineup: self.lineup,
            media_titles: self.media_titles,
            status_icons: self.status_icons,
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
    /// The content re-lays or redraws for a new edge, form, look, or band.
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
        restyle: old.ui_spec() != new.ui_spec(),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarChange, BarSpec, classify_bar_change, shown_icons};
    use crate::config::{
        BarForm, BarLineup, BarModule, BarModules, BarStyle, BarWidth, Details, DockEdge,
        StatusIcon, StatusIcons, WindowScope,
    };
    use crate::render::SurfaceOpacity;

    fn spec(edge: DockEdge, form: BarForm, band: f32) -> BarSpec {
        BarSpec {
            edge,
            form,
            style: BarStyle::Premium,
            details: Details::ALL,
            thickness_logical_pixels: if edge.is_horizontal() { band } else { 48.0 },
            width: BarWidth::Slim,
            clock_seconds: false,
            band_thickness_logical: band,
            lineup: BarLineup::home(BarModules::of(&BarModule::ALL)),
            window_scope: WindowScope::ThisScreen,
            is_main: true,
            media_titles: true,
            status_icons: StatusIcons::ALL,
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
            // Density: one reflow, and a new layout.
            (
                spec(DockEdge::Bottom, BarForm::Docked, 40.0),
                (true, None, true),
            ),
            // Aesthetic: a repaint only.
            (
                BarSpec {
                    style: BarStyle::Console,
                    ..docked
                },
                (false, None, true),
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
    fn the_cluster_drops_a_battery_the_machine_lacks_and_is_never_empty() {
        let volume = StatusIcons::NONE.with(StatusIcon::Volume);
        assert_eq!(shown_icons(StatusIcons::ALL, true), StatusIcons::ALL);
        assert_eq!(shown_icons(StatusIcons::ALL, false), StatusIcons::ALL.without(StatusIcon::Battery));
        let battery = StatusIcons::NONE.with(StatusIcon::Battery);
        assert_eq!(shown_icons(battery, true), battery);
        assert_eq!(shown_icons(battery, false), volume, "a desktop keeps the volume");
        assert_eq!(shown_icons(StatusIcons::NONE, true), volume);
        let docked = spec(DockEdge::Bottom, BarForm::Docked, 48.0);
        let fewer = BarSpec { status_icons: volume, ..docked };
        assert!(classify_bar_change(docked, fewer).restyle, "fewer icons lay the bar out again");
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
